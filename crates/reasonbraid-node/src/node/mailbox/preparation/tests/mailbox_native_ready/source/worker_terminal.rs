//! Actual original worker reader custody through canceled observers; no Node receipt grant.
use super::*;

fn diagnose_error(label: &str, result: &Result<(), MailboxHostError>) {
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
pub(super) async fn canceled(consumer: &crate::PreparedMailboxHostConsumer) {
    let cut = consumer.monotonic_deadline();
    let (entered, observing) = std::sync::mpsc::sync_channel(1);
    let (release, proceed) = std::sync::mpsc::channel();
    consumer.pause_worker_terminal_for_test(entered, proceed);
    let mut receiving = Box::pin(consumer.receive_worker_terminal_for_test());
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
        consumer.receive_worker_terminal_for_test().await,
        Err(MailboxHostError::WorkerTerminalClaimed)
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
    assert!(!consumer.worker_terminal_pending_for_test());
    consumer.assert_worker_terminal_data_for_test("reasonbraid synthetic startup response");
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original worker-terminal custody witness: actual source0/TLS then original Call/derived cut/full scope-bound answer+lifecycle+EOF read and retained DATA; actual native reader paused before join, observer dropped/spent claim/next Call refused; original cleanup actual worker0 direct wait/source loan returned yet reader held/key storage retained/close WouldBlock; cleanup observer dropped/release/recover exact native reader+source+worker joins/key Closed/full holds; decoded terminal DATA grants no original Node/body/outer/accounting/refund receipt");
}
