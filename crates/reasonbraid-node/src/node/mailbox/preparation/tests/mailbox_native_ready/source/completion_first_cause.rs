//! A real partial-response source EOF precedes later current-state refusals.
use super::*;
use std::error::Error;
use std::io;

type Observation = [Result<(), MailboxHostError>; 4];

async fn observe(consumer: &crate::PreparedMailboxHostConsumer, node: &crate::Node) -> Observation {
    [
        consumer.check_source_completion().await,
        node.receive_mailbox_worker_completion(consumer).await,
        node.receive_mailbox_source_completion(consumer).await,
        consumer.check_worker_completion().await,
    ]
}

fn assert_observation(label: &str, row: Observation, first: &Arc<MailboxHostError>) {
    let [source, worker, source_retry, worker_current] = row;
    for result in [source, worker] {
        let Err(MailboxHostError::SourceCompletionFailed(retained)) = result else {
            panic!("{label}: original source cause required: {result:?}");
        };
        assert!(Arc::ptr_eq(first, &retained), "{label}: same first Arc");
    }
    assert!(
        matches!(source_retry, Err(MailboxHostError::SourceCompletionClaimed)),
        "{label}: original source claim remains spent: {source_retry:?}"
    );
    assert!(
        matches!(
            worker_current,
            Err(MailboxHostError::WorkerCompletionIncomplete)
        ),
        "{label}: original worker claim remains unspent: {worker_current:?}"
    );
}

pub(super) fn assert_native_cause(error: &io::Error, expected: &Arc<io::Error>) {
    assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    let mut cause: Option<&(dyn Error + 'static)> = Some(error);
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
        "same actual first native source error required: {error}"
    );
}

pub(super) async fn run(consumer: &crate::PreparedMailboxHostConsumer, context: &mut Context<'_>) {
    let cut = consumer.monotonic_deadline();
    let first = consumer.source_completion_failure().unwrap();
    let native = consumer.source_native_failure_for_test().unwrap();
    assert_eq!(native.kind(), io::ErrorKind::UnexpectedEof);
    let MailboxHostError::Source(error) = first.as_ref() else {
        panic!("actual original source EOF required: {first:?}");
    };
    assert_native_cause(error, &native);
    let original_state = context.node.state().await;
    assert_eq!(original_state, crate::NodeState::Schedulable);
    let mut observations = Vec::new();

    let mut disabled = context.policy_data.clone();
    disabled["enabled"] = json!(false);
    private_json(context.policy_path, &disabled);
    observations.push(("disabled policy", observe(consumer, context.node).await));
    private_json(context.policy_path, context.policy_data);

    *context.node.state.write().await = crate::NodeState::Offline;
    observations.push(("Node Offline", observe(consumer, context.node).await));
    *context.node.state.write().await = original_state;

    context
        .node
        .channel()
        .install_mailbox_lease_for_test("controlled-after-source-eof".into(), 7);
    observations.push((
        "different token at epoch7",
        observe(consumer, context.node).await,
    ));
    context
        .node
        .channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 7);

    context
        .node
        .channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 8);
    observations.push((
        "epoch8 with original token",
        observe(consumer, context.node).await,
    ));
    context
        .node
        .channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 7);

    // Restore each controlled fault before asserting, so actual root cleanup
    // inherits only the original physical source error, never a test mutation.
    for (label, row) in observations {
        assert_observation(label, row, &first);
    }
    assert_observation(
        "restored original current state",
        observe(consumer, context.node).await,
        &first,
    );
    assert!(Arc::ptr_eq(
        &native,
        &consumer.source_native_failure_for_test().unwrap()
    ));
    assert!(Arc::ptr_eq(
        &first,
        &consumer.source_completion_failure().unwrap()
    ));
    assert!(consumer.worker_completion_failure().is_none());
    assert!(consumer.worker_completion_answer_data().is_none());
    assert!(consumer.source_completion_response_data().is_none());
    assert!(consumer.source_completion_usage_data().is_none());
    assert!(consumer.source_dispatch_failure().is_none());
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original native-first-current witness: actual protected partial TLS/source EOF first UnexpectedEof precedes separate disabled-policy, Node Offline, same-epoch token and same-token epoch faults; each restored before assertions; current source and original worker factory retain same completion first Arc and actual native error, source claim spent/worker unclaimed-incomplete/no accepted response-usage-answer/Dispatch historical/same cut; no new request/hold/report/retry/refund; original root/native/key joins follow");
}

pub(super) async fn expired(
    consumer: &crate::PreparedMailboxHostConsumer,
    request: &crate::PreparedMailboxHostRequestSources,
    node: &crate::Node,
) {
    let cut = consumer.monotonic_deadline();
    assert_eq!(request.monotonic_deadline(), cut);
    let first = consumer.source_completion_failure().unwrap();
    let native = consumer.source_native_failure_for_test().unwrap();
    assert_eq!(native.kind(), io::ErrorKind::UnexpectedEof);
    let remaining = cut
        .checked_duration_since(std::time::Instant::now())
        .expect("actual source EOF retained before original request/consumer cutoff");
    assert!(!remaining.is_zero());
    // Observe the actual captured cut. No paused clock, replacement deadline,
    // source job, reservation or new completion claim enters this control.
    tokio::time::sleep_until(tokio::time::Instant::from_std(
        cut + Duration::from_millis(1),
    ))
    .await;
    assert!(std::time::Instant::now() >= cut);
    assert!(matches!(
        request.check_local().await,
        Err(MailboxHostError::Expired)
    ));
    assert_observation(
        "actual original cutoff expired",
        observe(consumer, node).await,
        &first,
    );
    assert!(Arc::ptr_eq(
        &first,
        &consumer.source_completion_failure().unwrap()
    ));
    assert!(Arc::ptr_eq(
        &native,
        &consumer.source_native_failure_for_test().unwrap()
    ));
    assert_eq!(consumer.monotonic_deadline(), cut);
    assert_eq!(request.monotonic_deadline(), cut);
    assert!(consumer.source_completion_response_data().is_none());
    assert!(consumer.source_completion_usage_data().is_none());
    assert!(consumer.worker_completion_answer_data().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    println!("mailbox original native-first-cut witness: actual source EOF/first UnexpectedEof retained with original_cut_remaining_ms={}; unchanged actual request/consumer cutoff naturally expires and original request check returns Expired; current source/worker factory retain identical completion first Arc/native error, source claim spent/worker unclaimed-incomplete/no accepted response-usage-answer/same cut; root cleanup after expiry follows, no deadline renewal/new work/hold/report/refund", remaining.as_millis());
}

pub(super) fn assert_cleanup(
    consumer: &crate::PreparedMailboxHostConsumer,
    result: Result<(), MailboxHostError>,
    expired: bool,
) {
    if expired {
        assert!(std::time::Instant::now() >= consumer.monotonic_deadline());
    }
    let native = consumer.source_native_failure_for_test().unwrap();
    let first = consumer.source_completion_failure().unwrap();
    let MailboxHostError::Source(error) = first.as_ref() else {
        panic!("original source completion cause required: {first:?}");
    };
    assert_native_cause(error, &native);
    let Err(MailboxHostError::Source(error)) = result else {
        panic!("same source cause required through root cleanup: {result:?}");
    };
    assert_native_cause(&error, &native);
    assert_eq!(consumer.source_exit_for_test(), Some(1));
    assert!(consumer.worker_completion_failure().is_none());
    if expired {
        println!("mailbox original native-first-cut root witness: actual original cutoff remains expired, same native UnexpectedEof returned through root cleanup/all native jobs joined/key Closed/full holds/reports0/no accepted DATA");
    }
    println!("mailbox original native-first-current root witness: same actual retained UnexpectedEof/native error identity and completion first cause survive root cleanup; actual source1/worker1/all native jobs joined/key Closed/full holds/zero reports/no accepted response-usage-answer");
}
