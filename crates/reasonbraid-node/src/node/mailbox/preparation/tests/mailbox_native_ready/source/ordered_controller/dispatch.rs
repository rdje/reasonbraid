//! Retained actual once operations while original SQL and TLS waits are held.
use super::*;

pub(super) async fn run(
    call: &mut crate::MailboxHostCallController,
    node: &crate::Node,
    writer: &sqlx::SqlitePool,
    fixture: &mut tls::TlsFixture,
    sequence: u64,
) {
    assert!(call.source_result().is_none());
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let pending = tokio::time::timeout(
        Duration::from_millis(50),
        call.dispatch_and_complete_source(),
    )
    .await
    .is_err();
    // The original publisher claims before this real SQL wait. A second public
    // invocation must refuse without replacing or poisoning that actual claim.
    let duplicate = tokio::time::timeout(
        Duration::from_millis(50),
        node.publish_mailbox_source_dispatch(call.result().unwrap().unwrap().consumer()),
    )
    .await;
    block.rollback().await.unwrap();
    assert!(pending);
    assert!(matches!(
        duplicate,
        Ok(Err(MailboxHostError::SourceDispatchClaimed))
    ));
    assert!(call.source_result().is_none());
    let cut = call
        .result()
        .unwrap()
        .unwrap()
        .consumer()
        .monotonic_deadline();
    loop {
        let pending = tokio::time::timeout(
            Duration::from_millis(10),
            call.dispatch_and_complete_source(),
        )
        .await
        .is_err();
        assert!(
            pending,
            "held source completion must remain pending: {:?}",
            call.source_result()
        );
        let consumer = call.result().unwrap().unwrap().consumer();
        if consumer.source_dispatch_accepted_for_test() {
            break;
        }
        assert!(
            std::time::Instant::now() < cut,
            "original source cut expired before Dispatch"
        );
    }
    fixture.post_arrived_ordered(sequence);
    // Poll past the completed publisher into the same actual completion reader,
    // then lose only the outer observer while its TLS response remains held.
    let pending = tokio::time::timeout(
        Duration::from_millis(10),
        call.dispatch_and_complete_source(),
    )
    .await
    .is_err();
    let duplicate = node
        .receive_mailbox_source_completion(call.result().unwrap().unwrap().consumer())
        .await;
    release_response(fixture, sequence);
    assert!(pending);
    assert!(matches!(
        duplicate,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(call.source_result().is_none());
    call.dispatch_and_complete_source().await.unwrap();
    assert!(matches!(call.source_result(), Some(Ok(()))));
    call.dispatch_and_complete_source().await.unwrap();
    let consumer = call.result().unwrap().unwrap().consumer();
    assert!(consumer.source_dispatch_failure().is_none());
    assert!(consumer.source_completion_failure().is_none());
    consumer.check_source_completion().await.unwrap();
    println!("retained source controller witness: sequence={sequence}; SQL after original Dispatch claim and held TLS after original completion claim survive canceled observers; same first accepted result, no repeated publication/reader/source/CheckStart");
}

pub(super) fn release_response(fixture: &mut tls::TlsFixture, sequence: u64) {
    if sequence == 1 {
        fixture.release_ordered_first();
    } else {
        let stopped = fixture.finish().unwrap();
        assert_eq!(stopped["phase"], "stopped");
        let state = &stopped["state"];
        assert_eq!(state["requests"].as_array().unwrap().len(), 2);
        assert_eq!(state["responses_written"], 2);
        assert_eq!(state["handler_errors"], 0);
        assert_eq!(state["threads_consumed"], true);
        assert_eq!(state["lookup_empty"], true);
        assert_eq!(state["response_hold_timed_out"], false);
    }
}
