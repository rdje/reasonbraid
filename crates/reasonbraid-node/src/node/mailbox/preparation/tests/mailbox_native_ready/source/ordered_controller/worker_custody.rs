//! Original worker reader through SQL and native after-read observer loss.
use super::*;

pub(super) async fn run(
    call: &mut crate::MailboxHostCallController,
    node: &crate::Node,
    writer: &sqlx::SqlitePool,
) {
    assert!(matches!(call.source_result(), Some(Ok(()))));
    assert!(call.worker_result().is_none());
    let (entered, observing) = std::sync::mpsc::sync_channel(1);
    let (release, proceed) = std::sync::mpsc::channel();
    call.result()
        .unwrap()
        .unwrap()
        .consumer()
        .pause_worker_terminal_for_test(entered, proceed);
    let cut = call
        .result()
        .unwrap()
        .unwrap()
        .consumer()
        .monotonic_deadline();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let pending = tokio::time::timeout(Duration::from_millis(50), call.complete_worker())
        .await
        .is_err();
    let duplicate = node
        .receive_mailbox_worker_completion(call.result().unwrap().unwrap().consumer())
        .await;
    block.rollback().await.unwrap();
    if !pending || !matches!(duplicate, Err(MailboxHostError::WorkerCompletionClaimed)) {
        let _ = release.send(());
        let cleanup = call.finish_root_cleanup().await;
        panic!("original worker claim before SQL required: pending={pending}, duplicate={duplicate:?}, cleanup={cleanup:?}");
    }
    let mut observer = Box::pin(call.complete_worker());
    let pending_observer = &mut observer;
    let observed = tokio::time::timeout_at(tokio::time::Instant::from_std(cut), async move {
        loop {
            if observing.try_recv().is_ok() {
                break true;
            }
            tokio::select! {
                _ = pending_observer.as_mut() => break false,
                _ = tokio::time::sleep(Duration::from_millis(1)) => {}
            }
        }
    })
    .await;
    drop(observer);
    let native_pending = call
        .result()
        .unwrap()
        .unwrap()
        .consumer()
        .worker_terminal_pending_for_test();
    let no_answer = call
        .result()
        .unwrap()
        .unwrap()
        .consumer()
        .worker_completion_answer_data()
        .is_none();
    let no_failure = call
        .result()
        .unwrap()
        .unwrap()
        .consumer()
        .worker_completion_failure()
        .is_none();
    let retained_pending = call.worker_result().is_none();
    let released = release.send(());
    if !matches!(observed, Ok(true)) {
        let cleanup = call.finish_root_cleanup().await;
        panic!("actual original terminal after-read pause required: observed={observed:?}, result={:?},cleanup={cleanup:?}", call.worker_result());
    }
    assert!(native_pending && no_answer && no_failure && retained_pending && released.is_ok());
    call.complete_worker().await.unwrap();
    assert!(matches!(call.worker_result(), Some(Ok(()))));
    call.complete_worker().await.unwrap();
    let consumer = call.result().unwrap().unwrap().consumer();
    consumer.check_worker_completion().await.unwrap();
    let Some(crate::GuestMailboxAnswer::Answer(answer)) = consumer.worker_completion_answer_data()
    else {
        panic!("original accepted complete answer required");
    };
    assert_eq!(
        answer.as_str(),
        super::super::protected_response::full_answer()
    );
    assert!(consumer.worker_completion_failure().is_none());
    assert!(!consumer.worker_terminal_pending_for_test());
    consumer.assert_worker_terminal_data_for_test(answer.as_str());
    println!("retained worker controller witness: original claim before real SQL wait and actual native terminal after-read pause survive canceled observers; duplicate original worker claim refuses, partial native DATA grants no accepted answer, same retained future completes worker0/exact65536 answer and replays first result; no report or credit from wrapper");
}
