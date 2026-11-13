//! Actual native EOF and reader/key custody through two lost original observers.
use super::*;

pub(super) async fn run(consumer: &crate::PreparedMailboxHostConsumer, context: &mut Context<'_>) {
    let cut = consumer.monotonic_deadline();
    let host = context.cleanup_host.unwrap();
    context.tls.as_deref_mut().unwrap().post_arrived();
    let block = context.writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let (entered, observing) = std::sync::mpsc::sync_channel(1);
    let (release, proceed) = std::sync::mpsc::channel();
    consumer.pause_source_completion_for_test(entered, proceed);
    let mut receiving = Box::pin(context.node.receive_mailbox_source_completion(consumer));
    let pending_before = tokio::time::timeout(Duration::from_millis(10), &mut receiving)
        .await
        .is_err();
    // Consume the actual held fixture even if a registration witness was missed.
    let stopped = context.tls.as_deref_mut().unwrap().finish();
    let observed = tokio::time::timeout_at(tokio::time::Instant::from_std(cut), async move {
        loop {
            if observing.try_recv().is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await;
    let pending_after = if pending_before {
        tokio::time::timeout(Duration::from_millis(10), &mut receiving)
            .await
            .is_err()
    } else {
        false
    };
    let native_before_loss = consumer.source_native_failure_for_test();
    let reader_pending = consumer.source_completion_pending_for_test();
    drop(receiving); // Actual native EOF already exists; the caller does not own it.
    let rolled_back = block.rollback().await;
    let first = consumer.source_completion_failure();
    let source = consumer.check_source_completion().await;
    let worker = context
        .node
        .receive_mailbox_worker_completion(consumer)
        .await;
    let source_retry = context
        .node
        .receive_mailbox_source_completion(consumer)
        .await;
    let worker_current = consumer.check_worker_completion().await;

    let mut cleanup = Box::pin(host.finish_local_startup_cleanup());
    let witness = tokio::time::timeout(Duration::from_millis(500), async {
        loop {
            if consumer.source_completion_cleanup_retained_for_test() {
                break None;
            }
            tokio::select! {
                result=&mut cleanup=>break Some(result),
                _=tokio::time::sleep(Duration::from_millis(1))=>{}
            }
        }
    })
    .await;
    drop(cleanup); // The same host retains closing state and every actual handle.
    let closing = host.local_startup_cleanup_phase();
    let released = release.send(());
    let recovered = host.finish_local_startup_cleanup().await;

    // Assert only after release/recovery, so a missed witness cannot strand an
    // actual native reader or make key storage outlive the owning test session.
    tls::assert_stopped(&stopped.unwrap());
    rolled_back.unwrap();
    assert!(pending_before && observed.is_ok() && pending_after && reader_pending);
    assert!(
        matches!(witness, Ok(None)),
        "same native reader must hold root cleanup pending: {witness:?}"
    );
    assert_eq!(closing, crate::MailboxHostStartupCleanupPhase::Closing);
    assert!(released.is_ok());
    let native = native_before_loss.expect("actual native EOF before observer loss");
    assert_eq!(native.kind(), std::io::ErrorKind::UnexpectedEof);
    assert!(Arc::ptr_eq(
        &native,
        &consumer.source_native_failure_for_test().unwrap()
    ));
    let first = first.expect("actual source cause imported after caller loss");
    for result in [source, worker] {
        let Err(MailboxHostError::SourceCompletionFailed(retained)) = result else {
            panic!("original native source failure must precede worker claim: {result:?}");
        };
        assert!(Arc::ptr_eq(&first, &retained));
    }
    assert!(matches!(
        source_retry,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(matches!(
        worker_current,
        Err(MailboxHostError::WorkerCompletionIncomplete)
    ));
    assert!(Arc::ptr_eq(
        &first,
        &consumer.source_completion_failure().unwrap()
    ));
    let Err(MailboxHostError::Source(error)) = recovered else {
        panic!("same actual native source error through recovered host cleanup: {recovered:?}");
    };
    super::completion_first_cause::assert_native_cause(&error, &native);
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    assert!(!consumer.source_completion_pending_for_test());
    consumer.assert_stopped_native_jobs_for_test(1);
    assert!(consumer.source_dispatch_failure().is_none());
    assert!(consumer.source_completion_response_data().is_none());
    assert!(consumer.source_completion_usage_data().is_none());
    assert!(consumer.worker_completion_answer_data().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    assert_eq!(consumer.monotonic_deadline(), cut);
    context
        .tls
        .as_deref()
        .unwrap()
        .assert_partial_source_trace();
    println!("mailbox original native-first-observer witness: actual partial TLS/source EOF first UnexpectedEof stored before original completion caller loss while its real SQL wait remains pending; same first completion Arc/native error/source spent/worker unclaimed-incomplete/no accepted response-usage-answer; actual original host root cleanup dropped after source/drain joins while same native completed reader unjoined/key close WouldBlock/storage retained; release reader and recover same host root/all jobs/source1/worker1/key Closed/full holds/reports0/same cut, no new request/owner/hold/report/refund; natural-cut expiry is the separate original partial case");
}
