//! Actual original worker reader custody through canceled observers; no Node receipt grant.
use super::*;

pub(super) fn diagnose_error(label: &str, result: &Result<(), MailboxHostError>) {
    if let Err(error) = result {
        let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
        for index in 0..16 {
            let Some(actual) = cause else {
                break;
            };
            let message: String = actual.to_string().chars().take(512).collect();
            let kind = actual
                .downcast_ref::<std::io::Error>()
                .map(std::io::Error::kind);
            eprintln!("worker terminal diagnostic {label} cause[{index}] kind={kind:?}: {message}");
            cause = actual.source();
        }
    }
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original worker terminal reader/native custody"]
async fn mailbox_worker_terminal_custody_original_canceled_observer_keeps_key_until_join() {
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
        Some(ExecutionCase::SourceWorkerTerminalCanceled),
    )
    .await;
}
#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; actual original Node/source/worker completion"]
async fn mailbox_worker_terminal_custody_original_completion_agrees_after_actual_worker_wait() {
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
        Some(ExecutionCase::SourceWorkerCompletionTls),
    )
    .await;
}
pub(super) async fn unclaimed(
    consumer: &crate::PreparedMailboxHostConsumer,
    node: &crate::Node,
    foreign: &crate::Node,
) {
    assert!(matches!(
        consumer.check_worker_completion().await,
        Err(MailboxHostError::WorkerCompletionIncomplete)
    ));
    assert!(
        consumer.worker_completion_answer_data().is_none()
            && consumer.worker_completion_failure().is_none()
    );
    assert!(matches!(
        foreign.receive_mailbox_worker_completion(consumer).await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert!(matches!(
        node.receive_mailbox_worker_completion(consumer).await,
        Err(MailboxHostError::SourceCompletionIncomplete)
    ));
    assert!(consumer.worker_completion_failure().is_none());
}
pub(super) async fn accepted(consumer: &crate::PreparedMailboxHostConsumer, node: &crate::Node) {
    accepted_answer(consumer, node, "reasonbraid synthetic startup response").await;
}
pub(super) async fn accepted_answer(
    consumer: &crate::PreparedMailboxHostConsumer,
    node: &crate::Node,
    expected: &str,
) {
    let cut = consumer.monotonic_deadline();
    let result = node.receive_mailbox_worker_completion(consumer).await;
    if result.is_err() {
        let cleanup = consumer.finish_child_cleanup().await;
        diagnose_error("original agreement", &result);
        diagnose_error("original agreement cleanup", &cleanup);
        panic!("actual original worker agreement required: {result:?}, cleanup={cleanup:?}");
    }
    consumer.check_worker_completion().await.unwrap();
    consumer.check_source_completion().await.unwrap();
    let Some(crate::GuestMailboxAnswer::Answer(body)) = consumer.worker_completion_answer_data()
    else {
        panic!("accepted original complete answer DATA required");
    };
    assert_eq!(body.as_str(), expected);
    consumer.assert_worker_terminal_data_for_test(body.as_str());
    assert!(consumer.worker_completion_failure().is_none());
    assert!(matches!(
        node.receive_mailbox_worker_completion(consumer).await,
        Err(MailboxHostError::WorkerCompletionClaimed)
    ));
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original worker-completion agreement witness: same original Node/consumer/accepted source0/Dispatch/pin/request/budget/first cut; actual terminal reader and worker0 direct wait joined before current original SQL recheck, strict complete answer/lifecycle/EOF/source/VM flags agree; source completion current without live source, original answer getter/once claim/full holds; no new grant/cut/body digest/FIFO/outer terminal/accounting/refund proof");
}
pub(super) async fn canceled(consumer: &crate::PreparedMailboxHostConsumer, node: &crate::Node) {
    canceled_answer(consumer, node, "reasonbraid synthetic startup response").await;
}
pub(super) async fn canceled_answer(
    consumer: &crate::PreparedMailboxHostConsumer,
    node: &crate::Node,
    expected: &str,
) {
    let cut = consumer.monotonic_deadline();
    let (entered, observing) = std::sync::mpsc::sync_channel(1);
    let (release, proceed) = std::sync::mpsc::channel();
    consumer.pause_worker_terminal_for_test(entered, proceed);
    let mut receiving = Box::pin(node.receive_mailbox_worker_completion(consumer));
    let receive = &mut receiving;
    let observing_since = std::time::Instant::now();
    let observed = tokio::time::timeout_at(tokio::time::Instant::from_std(cut), async move {
        loop {
            if observing.try_recv().is_ok() {
                break None;
            }
            tokio::select! {
                result=receive.as_mut()=>break Some(result),
                _=tokio::time::sleep(Duration::from_millis(1))=>{}
            }
        }
    })
    .await;
    if !matches!(observed, Ok(None)) {
        eprintln!(
            "worker terminal observer phase={observed:?}, elapsed_ms={}, original_remaining_ms={}",
            observing_since.elapsed().as_millis(),
            cut.saturating_duration_since(std::time::Instant::now())
                .as_millis()
        );
        let _ = release.send(());
        let result = match observed {
            Ok(Some(result)) => result,
            _ => receiving.await,
        };
        let cleanup = consumer.finish_child_cleanup().await;
        diagnose_error("receive", &result);
        diagnose_error("cleanup", &cleanup);
        panic!("actual stored terminal DATA/native after-read pause required: receive={result:?},cleanup={cleanup:?}");
    }
    let pending = consumer.worker_terminal_pending_for_test();
    drop(receiving); // Logical caller loss cannot take actual reader/first result.
    let spent = matches!(
        node.receive_mailbox_worker_completion(consumer).await,
        Err(MailboxHostError::WorkerCompletionClaimed)
    );
    assert!(matches!(
        consumer.check_worker_completion().await,
        Err(MailboxHostError::WorkerCompletionIncomplete)
    ));
    assert!(
        consumer.worker_completion_answer_data().is_none()
            && consumer.worker_completion_failure().is_none()
    );
    consumer.assert_no_next_call_after_terminal_for_test().await;
    let mut cleanup = Box::pin(consumer.finish_child_cleanup());
    let witness = tokio::time::timeout(Duration::from_millis(500), async {
        loop {
            if consumer.worker_terminal_cleanup_retained_for_test() {
                break None;
            }
            tokio::select! {
                result=&mut cleanup=>break Some(result),
                _=tokio::time::sleep(Duration::from_millis(1))=>{}
            }
        }
    })
    .await;
    drop(cleanup);
    let released = release.send(());
    let recovered = consumer.finish_child_cleanup().await;
    assert!(pending && spent && matches!(witness, Ok(None)) && released.is_ok());
    recovered.expect("same actual worker/source/reader cleanup joins before key close");
    assert!(matches!(
        consumer.check_worker_completion().await,
        Err(MailboxHostError::WorkerCompletionIncomplete)
    ));
    assert!(
        consumer.worker_completion_answer_data().is_none()
            && consumer.worker_completion_failure().is_none()
    );
    assert!(!consumer.worker_terminal_pending_for_test());
    consumer.assert_worker_terminal_data_for_test(expected);
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original worker-terminal custody witness: actual source0/TLS then original Node completion claim/Call/derived cut/full scope-bound answer+lifecycle+EOF read and retained DATA; actual native reader paused before join, observer dropped/spent original claim/next Call refused; original completion stays incomplete/no accepted answer/no invented first cause before and after root cleanup; original cleanup actual worker0 direct wait/source loan returned yet reader held/key storage retained/close WouldBlock; cleanup observer dropped/release/recover exact native reader+source+worker joins/key Closed/full holds; native DATA cannot finish canceled original agreement or grant body/outer/accounting/refund receipt");
}
