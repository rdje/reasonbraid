//! Actual original admission refusals and fresh Dispatch at an owned TLS boundary.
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

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; actual original source Dispatch/TLS POST/held cancellation"]
async fn original_mailbox_source_fresh_dispatch_reaches_tls_and_cancels_before_response() {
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
        Some(ExecutionCase::SourceDispatchTls),
    )
    .await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original source captured token/epoch fencing"]
async fn original_mailbox_source_captured_token_and_epoch_refuse_before_native_dispatch() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::SourceDispatchPair,
        ExecutionCase::SourceDispatchEpoch,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; actual original SQL wait across first Call cutoff"]
async fn original_mailbox_source_sql_wait_crosses_first_cut_without_renewing_claim() {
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
        Some(ExecutionCase::SourceDispatchWaitCut),
    )
    .await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original post-metadata native token/epoch fencing"]
async fn original_mailbox_source_post_metadata_token_and_epoch_refuse_at_native_write() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::SourceDispatchNativePair,
        ExecutionCase::SourceDispatchNativeEpoch,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original native pre-write observer loss and retained cleanup"]
async fn original_mailbox_source_prewrite_observer_loss_retains_job_and_key_until_join() {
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
        Some(ExecutionCase::SourceDispatchNativeCanceled),
    )
    .await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original post-write observer loss at actual TLS boundary"]
async fn original_mailbox_source_postwrite_observer_loss_preserves_uncertainty_through_tls_and_join(
) {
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
        Some(ExecutionCase::SourceDispatchPostWriteCanceled),
    )
    .await;
}

async fn cancel_after_native_write(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
) {
    let cut = consumer.monotonic_deadline();
    context.tls.as_deref_mut().unwrap().arm();
    let (entered, observing) = std::sync::mpsc::sync_channel(1);
    let (release, proceed) = std::sync::mpsc::channel();
    consumer.pause_dispatch_for_test(false, entered, proceed);
    let mut publishing = Box::pin(context.node.publish_mailbox_source_dispatch(consumer));
    let publication = &mut publishing;
    let waiting = tokio::time::timeout(Duration::from_secs(2), async move {
        loop {
            if observing.try_recv().is_ok() {
                break None;
            }
            tokio::select! {
                result = publication.as_mut() => break Some(result),
                _ = tokio::time::sleep(Duration::from_millis(1)) => {}
            }
        }
    })
    .await;
    match waiting {
        Ok(None) => {}
        other => {
            let _ = release.send(());
            let result = match other {
                Ok(Some(result)) => result,
                _ => publishing.await,
            };
            panic!("actual native after-write pause required: {result:?}");
        }
    }
    let written_before_join = consumer.native_dispatch_pending_write_for_test();
    let accepted = matches!(
        consumer
            .source_dispatch_server_check_data()
            .map(|data| data.result()),
        Some(crate::MailboxWireMetadataResult::StartChecked { .. })
    );
    drop(publishing); // Written native bytes do not complete the original slot.
    let no_failure = consumer.source_dispatch_failure().is_none();
    let incomplete = matches!(
        consumer.check_source_dispatch().await,
        Err(MailboxHostError::SourceDispatchIncomplete)
    );
    let spent = matches!(
        context.node.publish_mailbox_source_dispatch(consumer).await,
        Err(MailboxHostError::SourceDispatchClaimed)
    );
    context.tls.as_deref_mut().unwrap().post_arrived();
    let mut cleanup = Box::pin(consumer.finish_child_cleanup());
    // Observe real source/drain joins and retained storage while the fixture
    // still holds its response and the actual native writer remains paused.
    // This bound renews neither the fixture's one-second hold nor any cut.
    let witness = tokio::time::timeout(Duration::from_millis(500), async {
        loop {
            if consumer.source_exit_for_test() == Some(1)
                && consumer.dispatch_cleanup_retained_for_test()
            {
                break None;
            }
            tokio::select! {
                result = &mut cleanup => break Some(result),
                _ = tokio::time::sleep(Duration::from_millis(1)) => {}
            }
        }
    })
    .await;
    drop(cleanup);
    // Always release both actual children before asserting a missed witness.
    let released = release.send(());
    let stopped = context.tls.as_deref_mut().unwrap().finish();
    let recovered = consumer.finish_child_cleanup().await;
    assert!(written_before_join && accepted && no_failure && incomplete && spent);
    assert!(matches!(witness, Ok(None)) && released.is_ok());
    recovered.expect("same original cleanup recovers actual written native job");
    tls::assert_stopped(&stopped.unwrap());
    consumer.assert_native_dispatch_written_for_test(); // Native DATA only.
    assert!(consumer.source_dispatch_failure().is_none());
    assert!(matches!(
        consumer.check_source_dispatch().await,
        Err(MailboxHostError::SourceDispatchIncomplete)
    ));
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original post-write observer-loss witness: actual registered native writer wrote Dispatch before original publication observer was dropped; fresh accepted StartChecked/claim remain incomplete/spent/no first error despite exact TLS POST; source1/drain actually joined with writer held/key storage retained/slot close WouldBlock before fixture EOF; cancel cleanup observer/release actual writer/fixture/recover same joins; written DATA never completes original publication or grants unused/refund");
}

async fn cancel_before_native_write(
    consumer: &crate::PreparedMailboxHostConsumer,
    node: &crate::Node,
) {
    let cut = consumer.monotonic_deadline();
    let (before, before_wait) = std::sync::mpsc::sync_channel(1);
    let (proceed, before_release) = std::sync::mpsc::channel();
    let (after, after_wait) = std::sync::mpsc::sync_channel(1);
    let (release, after_release) = std::sync::mpsc::channel();
    consumer.pause_dispatch_for_test(true, before, before_release);
    consumer.pause_dispatch_for_test(false, after, after_release);
    let mut publishing = Box::pin(node.publish_mailbox_source_dispatch(consumer));
    let publication = &mut publishing;
    let waiting = tokio::time::timeout(Duration::from_secs(2), async move {
        loop {
            if before_wait.try_recv().is_ok() {
                break None;
            }
            tokio::select! {
                result = publication.as_mut() => break Some(result),
                _ = tokio::time::sleep(Duration::from_millis(1)) => {}
            }
        }
    })
    .await;
    match waiting {
        Ok(None) => {}
        other => {
            let _ = proceed.send(());
            let _ = release.send(());
            let result = match other {
                Ok(Some(result)) => result,
                _ => publishing.await,
            };
            panic!("actual registered pre-write pause required: {result:?}");
        }
    }
    let accepted = matches!(
        consumer
            .source_dispatch_server_check_data()
            .map(|data| data.result()),
        Some(crate::MailboxWireMetadataResult::StartChecked { .. })
    );
    drop(publishing); // The actual original observer is lost; no substitute waiter.
    let initially_no_failure = consumer.source_dispatch_failure().is_none();
    let incomplete = matches!(
        consumer.check_source_dispatch().await,
        Err(MailboxHostError::SourceDispatchIncomplete)
    );
    let spent = matches!(
        node.publish_mailbox_source_dispatch(consumer).await,
        Err(MailboxHostError::SourceDispatchClaimed)
    );
    // Cancellation is not a stop or non-delivery proof. This subsequent
    // fixture revocation drives a known native failure while nobody awaits it.
    node.channel()
        .install_mailbox_lease_for_test("controlled-lost-observer-token".into(), 8);
    let proceeded = proceed.send(());
    let after_entered = tokio::time::timeout(Duration::from_secs(2), async move {
        while after_wait.try_recv().is_err() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await;
    let first = consumer.source_dispatch_failure();
    node.channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 7);
    let inspected = match consumer.check_source_dispatch().await {
        Err(MailboxHostError::SourceDispatchFailed(cause)) => Some(cause),
        _ => None,
    };
    let mut cleanup = Box::pin(consumer.finish_child_cleanup());
    let pending = tokio::time::timeout(Duration::from_secs(2), &mut cleanup).await;
    drop(cleanup); // Original registry retains its actual drain/writer handles.
    let retained = consumer.dispatch_cleanup_retained_for_test();
    let released = release.send(());
    let recovered = consumer.finish_child_cleanup().await;
    // Release and consume the original writer before asserting any witness.
    assert!(accepted && initially_no_failure && incomplete && spent);
    assert!(proceeded.is_ok() && after_entered.is_ok() && pending.is_err());
    assert!(retained && released.is_ok() && recovered.is_err());
    let first = first.expect("native failure retained despite lost publication observer");
    let MailboxHostError::Source(error) = &*first else {
        panic!("actual native source refusal required: {first:?}");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    let native = error
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<Arc<std::io::Error>>())
        .expect("actual retained native source error");
    assert!(matches!(
        native
            .get_ref()
            .and_then(|cause| cause.downcast_ref::<crate::MailboxExchangeError>()),
        Some(crate::MailboxExchangeError::SessionChanged)
    ));
    assert!(Arc::ptr_eq(&first, &inspected.unwrap()));
    assert!(Arc::ptr_eq(
        &first,
        &consumer.source_dispatch_failure().unwrap()
    ));
    consumer.assert_dispatch_refused_for_test();
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original pre-write observer-loss witness: actual accepted StartChecked/registered native pause, publication observer dropped with incomplete spent claim/no first failure; later fixture revocation retains exact native PermissionDenied/SessionChanged without caller; cleanup observer dropped while source/drain actually joined, native writer still held, key storage retained after loan return/actual slot close WouldBlock; release/recovered original joins, no Dispatch/retry/new cut/refund");
}

async fn replace_after_native_registration(
    consumer: &crate::PreparedMailboxHostConsumer,
    node: &crate::Node,
    case: ExecutionCase,
) -> Result<(), MailboxHostError> {
    let (entered, observing) = std::sync::mpsc::sync_channel(1);
    let (release, proceed) = std::sync::mpsc::channel();
    consumer.pause_dispatch_for_test(true, entered, proceed);
    let mut publishing = Box::pin(node.publish_mailbox_source_dispatch(consumer));
    let publication = &mut publishing;
    let waiting = tokio::time::timeout(Duration::from_secs(2), async move {
        loop {
            if observing.try_recv().is_ok() {
                break None;
            }
            tokio::select! {
                result = publication.as_mut() => break Some(result),
                _ = tokio::time::sleep(Duration::from_millis(1)) => {}
            }
        }
    })
    .await;
    let registered = matches!(&waiting, Ok(None));
    let metadata_accepted = matches!(
        consumer
            .source_dispatch_server_check_data()
            .map(|data| data.result()),
        Some(crate::MailboxWireMetadataResult::StartChecked { .. })
    );
    let no_failure_before_replacement = consumer.source_dispatch_failure().is_none();
    if registered {
        if case == ExecutionCase::SourceDispatchNativePair {
            node.channel().install_mailbox_lease_for_test(
                "controlled-native-source-replacement-token".into(),
                7,
            );
        } else {
            node.channel()
                .install_mailbox_lease_for_test(TOKEN.into(), 8);
        }
    }
    // Always release and consume the actual writer before asserting a missed
    // observation. No callback supplies an owner, grant, frame or new cutoff.
    let released = release.send(());
    let result = match waiting {
        Ok(Some(result)) => result,
        _ => publishing.await,
    };
    assert!(
        registered,
        "actual registered native writer must reach its before-write pause"
    );
    assert!(metadata_accepted && no_failure_before_replacement);
    assert!(released.is_ok());
    consumer.assert_dispatch_refused_for_test();
    println!("mailbox original native-write fence witness: fresh StartChecked accepted before actual registered native writer pause; only then same original token/epoch replaced, actual writer joined without Dispatch bytes; case={case:?}");
    result
}

async fn wait_across_cut(
    consumer: &crate::PreparedMailboxHostConsumer,
    writer: &sqlx::SqlitePool,
    node: &crate::Node,
) -> Result<(), MailboxHostError> {
    let cut = consumer.monotonic_deadline();
    let started = std::time::Instant::now();
    assert!(
        started < cut,
        "original source must still be current before SQL wait"
    );
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut publishing = Box::pin(node.publish_mailbox_source_dispatch(consumer));
    // Keep actively polling this same actual operation. An error that arrived
    // earlier but was merely left unobserved cannot satisfy the cutoff witness.
    let waiting = tokio::time::timeout_at(
        tokio::time::Instant::from_std(cut + Duration::from_millis(20)),
        &mut publishing,
    )
    .await;
    let observed = std::time::Instant::now();
    block.rollback().await.unwrap();
    let (still_waiting, result) = match waiting {
        Ok(result) => (false, result),
        Err(_) => (true, publishing.await),
    };
    assert!(
        still_waiting,
        "actual SQL operation must stay pending through cutoff; result={result:?}"
    );
    assert!(observed >= cut);
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original SQL-cut wait witness: same actual operation actively polled while SQLite writer held, still pending after immutable cutoff; initial_remaining_ms={}, observed_past_cut_ms={}, wait_ms={}; only then actual SQL released",
        cut.saturating_duration_since(started).as_millis(),
        observed.saturating_duration_since(cut).as_millis(),
        observed.duration_since(started).as_millis());
    result
}

pub(super) async fn run(
    consumer: &crate::PreparedMailboxHostConsumer,
    writer: &sqlx::SqlitePool,
    context: &mut Context<'_>,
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
    if case.known_report()
        || matches!(
            case,
            ExecutionCase::SourceCompletionEof
                | ExecutionCase::SourceCompletionTls
                | ExecutionCase::SourceWorkerTerminalCanceled
                | ExecutionCase::SourceWorkerCompletionTls
                | ExecutionCase::SourceResponseFull
                | ExecutionCase::SourceResponseFullCanceled
                | ExecutionCase::SourceResponsePartial
                | ExecutionCase::SourceResponsePartialObserverLost
                | ExecutionCase::SourceUsageUnknown
                | ExecutionCase::SourceUsageZero
                | ExecutionCase::SourceUsageOverInput
                | ExecutionCase::SourceUsageOverOutput
                | ExecutionCase::CompletedPolicyChanged
                | ExecutionCase::CompletedRequestReplaced
                | ExecutionCase::CompletedSelectedCertificateReplaced
                | ExecutionCase::CompletedWorkCertificateReplaced
                | ExecutionCase::CompletedCallIndexChanged
                | ExecutionCase::CompletedInputOwnerChanged
                | ExecutionCase::CompletedNodeOffline
                | ExecutionCase::CompletedSessionTokenChanged
                | ExecutionCase::CompletedSessionEpochChanged
        )
    {
        super::completed::run(consumer, context, case).await;
        return;
    }
    if case == ExecutionCase::SourceDispatchNativeCanceled {
        cancel_before_native_write(consumer, context.node).await;
        return;
    }
    if case == ExecutionCase::SourceDispatchPostWriteCanceled {
        cancel_after_native_write(consumer, context).await;
        return;
    }
    if case == ExecutionCase::SourceDispatchTls {
        context.tls.as_deref_mut().unwrap().arm();
        context
            .node
            .publish_mailbox_source_dispatch(consumer)
            .await
            .expect("actual original fresh source Dispatch");
        assert!(matches!(
            consumer
                .source_dispatch_server_check_data()
                .unwrap()
                .result(),
            crate::MailboxWireMetadataResult::StartChecked { .. }
        ));
        consumer.check_source_dispatch().await.unwrap();
        consumer.assert_native_dispatch_written_for_test();
        assert!(consumer.source_dispatch_failure().is_none());
        assert!(matches!(
            context.node.publish_mailbox_source_dispatch(consumer).await,
            Err(MailboxHostError::SourceDispatchClaimed)
        ));
        context.tls.as_deref_mut().unwrap().post_arrived();
        assert_eq!(consumer.monotonic_deadline(), cut);
        println!("mailbox original positive source admission witness: actual same-original Node/producer-backed Ready, foreign before-claim refusal, fresh fourth central CheckStart, joined native Dispatch writer/actual TLS POST under first cut/full hold; held response awaits original root cleanup, no response/terminal/accounting proof");
        return;
    }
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
        let result = if case == ExecutionCase::SourceDispatchWaitCut {
            wait_across_cut(consumer, writer, context.node).await
        } else if case.native_dispatch_fence() {
            replace_after_native_registration(consumer, context.node, case).await
        } else {
            context.node.publish_mailbox_source_dispatch(consumer).await
        };
        let Err(MailboxHostError::SourceDispatchFailed(first)) = result else {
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
        } else if case == ExecutionCase::SourceDispatchWaitCut {
            match &*first {
                MailboxHostError::Source(error) => {
                    assert_eq!(error.kind(), std::io::ErrorKind::TimedOut)
                }
                other => panic!("actual post-SQL physical Call timeout required: {other:?}"),
            }
            assert!(consumer.source_dispatch_server_check_data().is_none());
        } else if case.native_dispatch_fence() {
            let MailboxHostError::Source(error) = &*first else {
                panic!("actual native source refusal required: {first:?}");
            };
            assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
            let native = error
                .get_ref()
                .and_then(|cause| cause.downcast_ref::<Arc<std::io::Error>>())
                .expect("retained actual native source error");
            assert!(matches!(
                native
                    .get_ref()
                    .and_then(|cause| cause.downcast_ref::<crate::MailboxExchangeError>()),
                Some(crate::MailboxExchangeError::SessionChanged)
            ));
            assert!(matches!(
                consumer
                    .source_dispatch_server_check_data()
                    .unwrap()
                    .result(),
                crate::MailboxWireMetadataResult::StartChecked { .. }
            ));
            context
                .node
                .channel()
                .install_mailbox_lease_for_test(TOKEN.into(), 7);
            println!("mailbox original native-write first cause: actual inner SessionChanged retained as native PermissionDenied after accepted StartChecked; restoring fixture lease cannot replace first error or spent claim; case={case:?}");
        } else if matches!(
            case,
            ExecutionCase::SourceDispatchPair | ExecutionCase::SourceDispatchEpoch
        ) {
            assert!(matches!(
                &*first,
                MailboxHostError::Exchange(crate::MailboxExchangeError::SessionChanged)
            ));
            assert!(consumer.source_dispatch_server_check_data().is_none());
            // Restoring fixture state cannot replace the first original cause,
            // recreate its spent claim or qualify the stale central response.
            context
                .node
                .channel()
                .install_mailbox_lease_for_test(TOKEN.into(), 7);
            println!("mailbox original captured-pair fence witness: actual fresh HTTP response rejected as SessionChanged after original token/epoch replacement, no accepted metadata/native writer/Dispatch; restoring fixture lease cannot replace same first cause or spent claim; case={case:?}");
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
    if case.native_dispatch_fence() {
        consumer.assert_dispatch_refused_for_test();
    } else {
        consumer.assert_no_dispatch_for_test();
    }
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original source admission witness: actual original producer-backed Ready/Node; foreign same-label Node refuses before claim, original claim spent before SQL/fresh CheckStart, actual refusal retains first cause or canceled SQL stays incomplete as observed; no Dispatch bytes, any registered native writer actually joined; first cut/full hold unchanged; case={case:?}");
}

pub(super) fn assert_closed(
    consumer: &crate::PreparedMailboxHostConsumer,
    case: ExecutionCase,
    first: Option<Arc<MailboxHostError>>,
    tls_fixture: Option<&tls::TlsFixture>,
) {
    if case.over_bound_usage() {
        consumer.assert_native_dispatch_written_for_test();
        assert!(consumer.source_dispatch_failure().is_none());
        let retained = consumer.source_completion_failure().unwrap();
        assert!(matches!(
            &*retained,
            MailboxHostError::SourceCompletionRefused
        ));
        assert!(Arc::ptr_eq(&first.unwrap(), &retained));
        assert!(consumer.source_completion_response_data().is_none());
        assert!(consumer.source_completion_usage_data().is_none());
        assert!(consumer.worker_completion_answer_data().is_none());
        assert!(consumer.worker_completion_failure().is_none());
        let fixture = tls_fixture.unwrap();
        let (bytes, digest) = fixture.response_data();
        consumer.assert_physical_source_report_for_test(fixture.expected_usage(), (bytes, &digest));
        println!("mailbox original over-bound root witness: source0/reader/source/drain/worker joins/key Closed, unchanged physical report retained as DATA only, same SourceCompletionRefused Arc/spent original claim/no accepted source or worker report, Dispatch historical success/full holds/no reports/refund");
        return;
    }
    if case.known_report()
        || case.full_answer()
        || case.nullable_usage()
        || matches!(
            case,
            ExecutionCase::SourceCompletionTls
                | ExecutionCase::SourceWorkerTerminalCanceled
                | ExecutionCase::SourceWorkerCompletionTls
                | ExecutionCase::CompletedPolicyChanged
                | ExecutionCase::CompletedRequestReplaced
                | ExecutionCase::CompletedSelectedCertificateReplaced
                | ExecutionCase::CompletedWorkCertificateReplaced
                | ExecutionCase::CompletedCallIndexChanged
                | ExecutionCase::CompletedInputOwnerChanged
                | ExecutionCase::CompletedNodeOffline
                | ExecutionCase::CompletedSessionTokenChanged
                | ExecutionCase::CompletedSessionEpochChanged
        )
    {
        consumer.assert_native_dispatch_written_for_test();
        assert!(first.is_none() && consumer.source_completion_failure().is_none());
        assert!(consumer.source_dispatch_failure().is_none());
        super::completed::assert_report(consumer, tls_fixture.unwrap());
        println!("mailbox original positive completion root witness: actual source0/reader/source/drain/root joins and key Closed; immutable source extent/digest/known nullable counts retained, first cut/full holds unchanged; historical DATA grants no continuing source use/FIFO/outer terminal/refund");
        return;
    }
    if matches!(
        case,
        ExecutionCase::SourceCompletionEof
            | ExecutionCase::SourceResponsePartial
            | ExecutionCase::SourceResponsePartialObserverLost
    ) {
        consumer.assert_native_dispatch_written_for_test();
        assert!(consumer.source_dispatch_failure().is_none());
        assert!(Arc::ptr_eq(
            &first.unwrap(),
            &consumer.source_completion_failure().unwrap()
        ));
        assert!(
            consumer.source_completion_response_data().is_none()
                && consumer.source_completion_usage_data().is_none()
        );
        println!("mailbox original completed EOF root witness: source1/reader/source/drain/worker joins/key Closed, same completion first cause, published Dispatch stays historically successful, no completed response/usage DATA/full holds unchanged");
        return;
    }
    if case == ExecutionCase::SourceDispatchPostWriteCanceled {
        consumer.assert_native_dispatch_written_for_test();
        assert!(first.is_none() && consumer.source_dispatch_failure().is_none());
        println!("mailbox original incomplete post-write publication joined: same actual native written job/source/clock/preparation/Ready/drain and worker consumed before key Closed; original publication stays incomplete with no invented first error; full holds/unknown/no response/answer/unused/refund");
        return;
    }
    if case == ExecutionCase::SourceDispatchTls {
        consumer.assert_native_dispatch_written_for_test();
        assert!(first.is_none() && consumer.source_dispatch_failure().is_none());
        println!("mailbox original positive Dispatch joined: actual published native writer/source/clock/preparation/Ready/drain consumed before key Closed; source canceled before held TLS response release, first cut/full hold preserved; no response/answer/unused/refund");
        return;
    }
    if case.native_dispatch_fence() || case == ExecutionCase::SourceDispatchNativeCanceled {
        consumer.assert_dispatch_refused_for_test();
    } else {
        consumer.assert_no_dispatch_for_test();
    }
    if case.refuses_source_dispatch() {
        assert!(Arc::ptr_eq(
            &first.unwrap(),
            &consumer.source_dispatch_failure().unwrap()
        ));
    } else {
        assert!(first.is_none() && consumer.source_dispatch_failure().is_none());
    }
    println!("mailbox original source refused/canceled admission joined: same original first cause/incomplete claim, no Dispatch; any registered native writer actually joined; root joins actual source/clock/preparation/Ready/drain and worker before key closure; case={case:?}");
}
