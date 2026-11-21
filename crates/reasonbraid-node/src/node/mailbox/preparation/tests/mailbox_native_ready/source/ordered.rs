//! Actual public CLI follow-up, two original consumers and one known settlement.
use super::*;
use reasonbraid_core::{MailboxOutcome, MailboxResources, MailboxUsage};

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; actual original two-Call Node/source/worker joins and accounting"]
async fn original_mailbox_node_ordered_calls_settle_their_original_completions_once() {
    selected(ExecutionCase::KnownReportOrdered).await;
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; actual original consumer-list refusals before first known choice"]
async fn original_mailbox_node_ordered_consumer_refusals_preserve_the_first_choice() {
    selected(ExecutionCase::KnownReportOrderedRegistry).await;
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; omitted earlier usage retains full original token holds"]
async fn original_mailbox_node_ordered_missing_usage_retains_original_holds() {
    selected(ExecutionCase::KnownReportOrderedUnknownUsage).await;
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; accepted earlier source survives its original budget expiry only as history"]
async fn original_mailbox_node_ordered_accepted_prior_cut_is_not_renewed() {
    selected(ExecutionCase::KnownReportOrderedPriorExpired).await;
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; expired actual final consumer refuses known and retains full unknown holds"]
async fn original_mailbox_node_ordered_expired_final_keeps_full_unknown_holds() {
    selected(ExecutionCase::KnownReportOrderedFinalExpired).await;
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; ordered first choices survive settlement fault/cancellation and Offline retry"]
async fn original_mailbox_node_ordered_first_choices_survive_faults_and_retry() {
    for case in [
        ExecutionCase::KnownReportOrderedPriorUnknown,
        ExecutionCase::KnownReportOrderedWriteRetry,
    ] {
        selected(case).await;
    }
}

async fn selected(case: ExecutionCase) {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS").unwrap();
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_start(&assets, &artifacts, false, Some(case), true).await;
}

async fn prepare(
    request: &crate::PreparedMailboxHostRequestSources,
    binding: &crate::PreparedMailboxHostCallSource,
    writer: &sqlx::SqlitePool,
) -> (
    crate::PreparedMailboxHostSourceInputs,
    crate::PreparedMailboxHostConsumer,
) {
    let inputs = request.prepare_source_inputs(binding).await.unwrap();
    let endpoint = inputs.prepare_source_endpoint().await.unwrap();
    let credential = inputs.prepare_credential_inputs().await.unwrap();
    credential.prepare_consumer_sources().await.unwrap();
    credential.prepare_consumer_environment().await.unwrap();
    let consumer = credential.prepare_consumer().await.unwrap();
    consumer.receive_clock().await.unwrap();
    super::ready::run(
        &consumer,
        &inputs,
        writer,
        ExecutionCase::KnownReportOrdered,
    )
    .await;
    assert_eq!(consumer.monotonic_deadline(), inputs.monotonic_deadline());
    assert!(inputs
        .retained_source_endpoint()
        .unwrap()
        .is_same_source_endpoint(&endpoint));
    (inputs, consumer)
}

pub(in super::super) async fn run(mut control: composed_start::Context, case: ExecutionCase) {
    let unknown_tokens = matches!(
        case,
        ExecutionCase::KnownReportOrderedUnknownUsage | ExecutionCase::KnownReportOrderedWriteRetry
    );
    let expired_prior = case == ExecutionCase::KnownReportOrderedPriorExpired;
    let expired_final = case == ExecutionCase::KnownReportOrderedFinalExpired;
    let prior_unknown = case == ExecutionCase::KnownReportOrderedPriorUnknown;
    let unknown_outcome = expired_final || prior_unknown;
    let host = control.intent.attachment();
    let hold = host.local_hold().clone();
    let command = hold.command_id;
    let cut = host.monotonic_deadline();
    let started = control
        .node
        .start_mailbox_host(&control.intent, &control.profile)
        .await
        .unwrap();
    let mut bindings = Vec::new();
    let foreign_binding = control.bindings.take().map(|(first, foreign)| {
        bindings.push(first);
        foreign
    });
    assert_eq!(foreign_binding.is_none(), expired_prior);
    if expired_prior {
        assert_eq!(control.intent.retained_call_count().await, 0);
    }
    let mut sources = Vec::new();
    let mut consumers = Vec::new();
    let mut requests = Vec::new();
    let mut captures = Vec::new();
    for sequence in 1..=2 {
        if sequence == 2 && !expired_prior {
            bindings.push(prepare_budget_binding(&control.intent).await);
        }
        let received = started.ready().receive_call().await.unwrap();
        if expired_prior {
            // Mint a new original budget after this actual Call arrives. Never
            // replace a preallocated owner or alter an existing captured cut.
            let wall = if sequence == 1 { 8 } else { 40 };
            bindings.push(prepare_budget_binding_with_wall(&control.intent, wall).await);
            assert_eq!(
                control.intent.retained_call_count().await,
                sequence as usize
            );
        }
        assert_eq!(received.data().sequence(), sequence);
        assert_eq!(
            received.data().scope_id(),
            started.ready().data().scope_id()
        );
        assert_eq!(
            received.data().input_sha256(),
            format!("{:x}", sha2::Sha256::digest(host.run().encoded_payload()))
        );
        assert!(started
            .ready()
            .retained_received_call(sequence)
            .unwrap()
            .is_same_received_call(&received));
        let request = received
            .prepare_request_sources(started.operator_sources())
            .await
            .unwrap();
        if let Some(foreign) = &foreign_binding {
            assert!(matches!(
                request.prepare_source_inputs(foreign).await,
                Err(MailboxHostError::ForeignOriginal)
            ));
        }
        let raw = std::fs::read(
            reasonbraid_core::repository_root()
                .unwrap()
                .join(received.data().work())
                .join("request.json"),
        )
        .unwrap();
        assert_eq!(raw.len(), request.request_bytes());
        assert_eq!(
            format!("{:x}", sha2::Sha256::digest(&raw)),
            received.data().request_sha256()
        );
        let fixture = control.tls.as_mut().unwrap();
        fixture.expect_ordered_request(sequence, &raw);
        let (inputs, consumer) =
            prepare(&request, &bindings[sequence as usize - 1], &control.writer).await;
        fixture.arm_ordered(sequence);
        control
            .node
            .publish_mailbox_source_dispatch(&consumer)
            .await
            .unwrap();
        fixture.post_arrived_ordered(sequence);
        let mut receiving = Box::pin(control.node.receive_mailbox_source_completion(&consumer));
        let pending = tokio::time::timeout(Duration::from_millis(10), &mut receiving).await;
        // Release the exact held response before asserting any observer witness.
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
        let (was_pending, result) = match pending {
            Err(_) => (true, receiving.as_mut().await),
            Ok(result) => (false, result),
        };
        drop(receiving);
        result.expect("actual original ordered source completion");
        assert!(was_pending);
        consumer.check_source_completion().await.unwrap();
        assert_eq!(consumer.source_exit_for_test(), Some(0));
        assert_eq!(
            consumer.source_completion_usage_data(),
            Some(if unknown_tokens && sequence == 1 {
                (1, None, None)
            } else {
                (1, Some(1), Some(1))
            })
        );
        captures.push(raw);
        requests.push(received);
        sources.push(inputs);
        consumers.push(consumer);
    }
    assert_ne!(captures[0], captures[1]);
    assert_ne!(
        requests[0].data().request_sha256(),
        requests[1].data().request_sha256()
    );
    assert_ne!(requests[0].data().work(), requests[1].data().work());
    assert!(matches!(
        started.ready().receive_call().await,
        Err(MailboxHostError::CallCapacity)
    ));
    let final_consumer = &consumers[1];
    let answer = super::protected_response::full_answer();
    super::worker_terminal::accepted_answer(final_consumer, &control.node, &answer).await;
    if expired_prior {
        let prior_cut = consumers[0].monotonic_deadline();
        assert_eq!(prior_cut, bindings[0].monotonic_deadline());
        assert_eq!(prior_cut, sources[0].monotonic_deadline());
        assert!(prior_cut < final_consumer.monotonic_deadline());
        assert!(prior_cut < cut);
        tokio::time::sleep_until(tokio::time::Instant::from_std(
            prior_cut + Duration::from_millis(1),
        ))
        .await;
        assert!(std::time::Instant::now() >= prior_cut);
        assert!(std::time::Instant::now() < final_consumer.monotonic_deadline());
        assert!(std::time::Instant::now() < cut);
        assert!(matches!(
            bindings[0].check_local().await,
            Err(MailboxHostError::Expired)
        ));
        assert!(matches!(
            sources[0].check_local().await,
            Err(MailboxHostError::Expired)
        ));
        let credential = sources[0].retained_credential_inputs().unwrap();
        assert_eq!(credential.monotonic_deadline(), prior_cut);
        let credential_check = credential.check_local().await;
        super::worker_terminal::diagnose_error("expired prior credential", &credential_check);
        assert!(matches!(
            credential_check,
            Err(MailboxHostError::Source(error))
                if error.kind() == std::io::ErrorKind::InvalidData
        ));
        assert!(consumers[0].source_completion_failure().is_none());
        assert_eq!(
            consumers[0].source_completion_usage_data(),
            Some((1, Some(1), Some(1)))
        );
        final_consumer.check_worker_completion().await.unwrap();
        println!("mailbox accepted prior-cut witness: original first budget/input refuse Expired and same-cut credential refuses Source(InvalidData) after accepted source0; retained first completion has no failure or renewed permission, final worker/root remain current before original ordered settlement");
    }
    let original = host.original_data().command().as_parts();
    let input = original.input.as_parts();
    let mut root = control
        .node
        .journal()
        .mailbox_local_root(
            input.tenant_id,
            input.recipient_role,
            &original.root.root_message_id,
        )
        .await
        .unwrap()
        .unwrap();
    let maxima = sqlx::query_as::<_, (String, i64, i64, i64, i64, i64, i64)>(
        "SELECT call_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes FROM mailbox_host_call_holds ORDER BY call_id")
        .fetch_all(&control.writer).await.unwrap();
    assert_eq!(maxima.len(), 2);
    let originals: Vec<_> = consumers.iter().collect();
    if case == ExecutionCase::KnownReportOrderedRegistry {
        registry_refusals(&control, &host, &consumers).await;
        assert_eq!(
            control
                .node
                .journal()
                .mailbox_local_root(
                    input.tenant_id,
                    input.recipient_role,
                    &original.root.root_message_id
                )
                .await
                .unwrap()
                .unwrap(),
            root
        );
    }
    let saved = if expired_final {
        final_cut_refusal(&control, &host, &consumers).await
    } else if prior_unknown {
        unknown_first_choice(&control, &host, &consumers).await
    } else if case == ExecutionCase::KnownReportOrderedWriteRetry {
        crate::node::mailbox::host::assert_known_write_retry(
            &control.node,
            &originals,
            &host,
            &control.writer,
        )
        .await
    } else {
        control
            .node
            .record_mailbox_host_known_calls(&originals)
            .await
            .unwrap()
    };
    if unknown_outcome {
        assert!(matches!(
            &saved.report.outcome,
            MailboxOutcome::OutcomeUnknown {
                reason: reasonbraid_core::MailboxUnknownReason::CompletionUnavailable
            }
        ));
        assert_eq!(saved.report.usage, None);
    } else {
        let MailboxOutcome::Answer { body } = &saved.report.outcome else {
            panic!("actual final original answer required")
        };
        assert_eq!(body.as_str(), answer);
        assert_eq!(
            saved.report.usage,
            Some(MailboxUsage {
                calls: Some(2),
                input_tokens: (!unknown_tokens).then_some(2),
                output_tokens: (!unknown_tokens).then_some(2),
                wall_clock_seconds: None
            })
        );
        root.held.calls = 0;
        if !unknown_tokens {
            root.held.input_tokens = 0;
            root.held.output_tokens = 0;
        }
        root.charged = MailboxResources {
            calls: 2,
            input_tokens: if unknown_tokens { 0 } else { 2 },
            output_tokens: if unknown_tokens { 0 } else { 2 },
            wall_clock_seconds: 0,
        };
        root.slots -= 1;
    }
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    for consumer in &consumers {
        consumer.assert_stopped_native_jobs_for_test(0);
        assert!(consumer.source_completion_failure().is_none());
    }
    for inputs in &sources {
        assert_eq!(
            inputs.local_credential_inputs_phase(),
            crate::MailboxHostCredentialInputsPhase::Closed
        );
    }
    crate::node::mailbox::host::assert_execution_native_exit(started.ready(), 0);
    *control.node.state.write().await = NodeState::Offline;
    assert_eq!(
        control
            .node
            .record_mailbox_host_known_calls(&originals)
            .await
            .unwrap(),
        saved
    );
    assert_eq!(
        control
            .node
            .record_mailbox_host_unknown(&host)
            .await
            .unwrap(),
        saved
    );
    assert_eq!(
        control
            .node
            .journal()
            .mailbox_local_root(
                input.tenant_id,
                input.recipient_role,
                &original.root.root_message_id
            )
            .await
            .unwrap()
            .unwrap(),
        root
    );
    assert_eq!(
        control
            .node
            .journal()
            .mailbox_local_hold(command)
            .await
            .unwrap()
            .unwrap(),
        hold
    );
    assert_eq!(sqlx::query_as::<_, (String, i64, i64, i64, i64, i64, i64)>(
        "SELECT call_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes FROM mailbox_host_call_holds ORDER BY call_id")
        .fetch_all(&control.writer).await.unwrap(), maxima);
    assert_eq!(host.monotonic_deadline(), cut);
    assert_eq!(
        std::fs::read_dir(control.fixture.join("runtime-attempts"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(
        std::fs::read_dir(control.fixture.join("provider-attempts"))
            .unwrap()
            .count(),
        2
    );
    drop(control.tls.take());
    control.writer.close().await;
    if expired_final {
        println!("mailbox expired final Node witness: actual two source0 completions/full65536 answer/worker0 precede original final-cut expiry; known refuses before first choice, honest unknown keeps full holds/slot with no settlement/charge, all original source/worker/VM/root joins/closed keys and exact Offline replay, immutable hold/maxima/cuts; synthetic loopback only");
    } else if prior_unknown {
        println!("mailbox ordered first unknown witness: actual source0/source0/full answer/worker0 still current when unknown wins; known entry preserves exact first unknown before expiry and after cleanup/Offline, full holds/slot and zero settlement/charge, all original native joins/closed keys and immutable hold/maxima/cut; synthetic loopback only");
    } else {
        println!("mailbox original ordered Node witness: actual pinned public CLI tool call/follow-up, two distinct original request/Call/budget/source0 completions, full65536 final answer/worker0/VM/root joins and closed keys; original aggregate calls2/unknown_tokens={unknown_tokens}/wall unknown, one settlement/slot release, immutable hold/maxima/cut and Offline first-choice replay without repeated charge; synthetic loopback only, selected refusals/cuts/faults remain separately owned");
    }
}

async fn unknown_first_choice(
    control: &composed_start::Context,
    host: &crate::MailboxHostAttachment,
    consumers: &[crate::PreparedMailboxHostConsumer],
) -> crate::MailboxSavedReport {
    let final_consumer = consumers.last().unwrap();
    let cut = final_consumer.monotonic_deadline();
    final_consumer.check_worker_completion().await.unwrap();
    assert!(std::time::Instant::now() < cut);
    let saved = control
        .node
        .record_mailbox_host_unknown(host)
        .await
        .unwrap();
    assert!(std::time::Instant::now() < cut);
    let originals: Vec<_> = consumers.iter().collect();
    assert_eq!(
        control
            .node
            .record_mailbox_host_known_calls(&originals)
            .await
            .unwrap(),
        saved
    );
    assert!(std::time::Instant::now() < cut);
    for consumer in consumers {
        assert!(consumer.source_completion_failure().is_none());
        assert!(consumer.worker_completion_failure().is_none());
    }
    host.finish_local_startup_cleanup().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM mailbox_local_settlements")
            .fetch_one(&control.writer)
            .await
            .unwrap(),
        0
    );
    saved
}

async fn final_cut_refusal(
    control: &composed_start::Context,
    host: &crate::MailboxHostAttachment,
    consumers: &[crate::PreparedMailboxHostConsumer],
) -> crate::MailboxSavedReport {
    let final_consumer = consumers.last().unwrap();
    let command = host.local_hold().command_id;
    let original = host.original_data().command().as_parts();
    let input = original.input.as_parts();
    let root = control
        .node
        .journal()
        .mailbox_local_root(
            input.tenant_id,
            input.recipient_role,
            &original.root.root_message_id,
        )
        .await
        .unwrap()
        .unwrap();
    let attempt = control
        .node
        .journal()
        .mailbox_attempt(command)
        .await
        .unwrap()
        .unwrap();
    let cut = final_consumer.monotonic_deadline();
    final_consumer.check_worker_completion().await.unwrap();
    tokio::time::sleep_until(tokio::time::Instant::from_std(
        cut + Duration::from_millis(1),
    ))
    .await;
    assert!(std::time::Instant::now() >= cut);
    assert_eq!(final_consumer.monotonic_deadline(), cut);
    let originals: Vec<_> = consumers.iter().collect();
    let refusal = control
        .node
        .record_mailbox_host_known_calls(&originals)
        .await
        .map(|_| ());
    super::worker_terminal::diagnose_error("expired final known choice", &refusal);
    assert!(matches!(
        refusal,
        Err(MailboxHostError::Source(error))
            if error.kind() == std::io::ErrorKind::TimedOut
    ));
    assert_eq!(
        host.local_phase().await,
        crate::MailboxHostLocalPhase::IntentRecorded
    );
    assert!(control
        .node
        .journal()
        .mailbox_report(command)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        control
            .node
            .journal()
            .mailbox_attempt(command)
            .await
            .unwrap()
            .unwrap(),
        attempt
    );
    for consumer in consumers {
        assert!(consumer.source_completion_failure().is_none());
        assert!(consumer.worker_completion_failure().is_none());
    }
    assert_eq!(
        control
            .node
            .journal()
            .mailbox_local_root(
                input.tenant_id,
                input.recipient_role,
                &original.root.root_message_id,
            )
            .await
            .unwrap()
            .unwrap(),
        root
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM mailbox_local_settlements")
            .fetch_one(&control.writer)
            .await
            .unwrap(),
        0
    );
    let saved = control
        .node
        .record_mailbox_host_unknown(host)
        .await
        .unwrap();
    host.finish_local_startup_cleanup().await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM mailbox_local_settlements")
            .fetch_one(&control.writer)
            .await
            .unwrap(),
        0
    );
    saved
}

async fn registry_refusals(
    control: &composed_start::Context,
    host: &crate::MailboxHostAttachment,
    consumers: &[crate::PreparedMailboxHostConsumer],
) {
    enum Expected {
        Registry,
        Foreign,
        LastWorker,
    }
    let (first, last) = (&consumers[0], &consumers[1]);
    let command = host.local_hold().command_id;
    let attempt = control
        .node
        .journal()
        .mailbox_attempt(command)
        .await
        .unwrap()
        .unwrap();
    for (label, node, originals, expected) in [
        ("empty", &control.node, vec![], Expected::Registry),
        (
            "over-capacity",
            &control.node,
            vec![last; 9],
            Expected::Registry,
        ),
        (
            "missing-earlier",
            &control.node,
            vec![last],
            Expected::Registry,
        ),
        (
            "duplicate",
            &control.node,
            vec![last, last],
            Expected::Registry,
        ),
        (
            "reversed",
            &control.node,
            vec![last, first],
            Expected::LastWorker,
        ),
        (
            "foreign-Node",
            &control.foreign,
            vec![first, last],
            Expected::Foreign,
        ),
    ] {
        let remaining = last
            .monotonic_deadline()
            .saturating_duration_since(std::time::Instant::now());
        eprintln!(
            "original consumer list {label}: remaining_ms={}",
            remaining.as_millis()
        );
        let error = node
            .record_mailbox_host_known_calls(&originals)
            .await
            .unwrap_err();
        assert!(
            matches!(
                (expected, &error),
                (Expected::Registry, MailboxHostError::CallConflict)
                    | (Expected::Foreign, MailboxHostError::ForeignOriginal)
                    | (
                        Expected::LastWorker,
                        MailboxHostError::WorkerCompletionIncomplete
                    )
            ),
            "{label}: actual original refusal required: {error:?}"
        );
        assert_eq!(
            host.local_phase().await,
            crate::MailboxHostLocalPhase::IntentRecorded
        );
        assert!(control
            .node
            .journal()
            .mailbox_report(command)
            .await
            .unwrap()
            .is_none());
        assert_eq!(
            control
                .node
                .journal()
                .mailbox_attempt(command)
                .await
                .unwrap()
                .unwrap(),
            attempt
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM mailbox_local_settlements")
                .fetch_one(&control.writer)
                .await
                .unwrap(),
            0
        );
        for consumer in consumers {
            assert!(consumer.source_completion_failure().is_none());
            assert!(consumer.worker_completion_failure().is_none());
        }
    }
    let remaining = last
        .monotonic_deadline()
        .saturating_duration_since(std::time::Instant::now());
    eprintln!(
        "original consumer list final current check: remaining_ms={}",
        remaining.as_millis()
    );
    let checked = last.check_worker_completion().await;
    super::worker_terminal::diagnose_error("consumer-list final current check", &checked);
    checked.unwrap();
    println!("mailbox original consumer refusal witness: empty/over-capacity/missing-earlier/duplicate/reversed/foreign-Node actual borrowed lists refuse before first choice; last-worker incompleteness is preserved for reversed order; original phase/attempt/root/full holds/cuts unchanged, no report/settlement/first native failure, same final completion still current before one valid aggregate");
}
