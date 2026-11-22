//! New composed Ready owner, using existing original source/terminal proof APIs.
use super::*;
use sha2::Digest;
mod accepted_cycle;
mod dispatch;
mod next_custody;
mod worker_custody;

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; retained two-Call source Ready controller"]
async fn original_mailbox_call_controller_retains_two_ready_sources_and_first_results() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS").unwrap();
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_start(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::KnownReportOrderedController),
        true,
    )
    .await;
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; retained guarded source operations after observer loss"]
async fn original_mailbox_source_controller_retains_dispatch_completion_and_first_results() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS").unwrap();
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_start(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::KnownReportOrderedSourceController),
        true,
    )
    .await;
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; retained original final worker completion"]
async fn original_mailbox_worker_controller_retains_terminal_and_first_results() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS").unwrap();
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_start(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::KnownReportOrderedWorkerController),
        true,
    )
    .await;
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; retained original known report storage retry"]
async fn original_mailbox_report_controller_retains_choice_and_retries_only_persistence() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS").unwrap();
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_start(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::KnownReportOrderedReportController),
        true,
    )
    .await;
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; unknown after canceled pre-choice known observer"]
async fn original_mailbox_report_controller_preserves_unknown_after_prechoice_cleanup() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS").unwrap();
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_start(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::KnownReportOrderedUnknownController),
        true,
    )
    .await;
}

pub(in super::super) async fn run(mut control: composed_start::Context, case: ExecutionCase) {
    let retained_source = matches!(
        case,
        ExecutionCase::KnownReportOrderedSourceController
            | ExecutionCase::KnownReportOrderedWorkerController
            | ExecutionCase::KnownReportOrderedReportController
            | ExecutionCase::KnownReportOrderedUnknownController
    );
    let unknown_report = case == ExecutionCase::KnownReportOrderedUnknownController;
    let retained_report =
        unknown_report || case == ExecutionCase::KnownReportOrderedReportController;
    let retained_worker =
        retained_report || case == ExecutionCase::KnownReportOrderedWorkerController;
    assert!(control.bindings.is_none());
    let host = control.intent.attachment();
    let hold = host.local_hold().clone();
    let cut = host.monotonic_deadline();
    let command = hold.command_id;
    let original = host.original_data().command().as_parts();
    let input = original.input.as_parts();
    let mut expected_root = control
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
    let mut startup = control
        .node
        .mailbox_host_startup_controller(control.intent, &control.profile)
        .unwrap();
    let first_start = startup.start().await.unwrap() as *const _ as usize;
    remaining("startup Ready", cut);
    let maximum = HostBudgetLimits::new(
        reasonbraid_core::BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(10),
            output_tokens: Some(2048),
            wall_clock_seconds: Some(40),
        },
        2 * 1024 * 1024,
        2 * 1024 * 1024,
    )
    .unwrap();
    let mut calls = Vec::new();
    let mut captures = Vec::new();
    let mut next_reads = Vec::new();
    for sequence in 1..=2 {
        if case.accepted_retirement() {
            let mut next = startup.next_step_controller().unwrap();
            next_custody::receive(
                &mut next,
                startup.result().unwrap().unwrap().ready(),
                crate::MailboxHostNextKind::Call,
                sequence == 1,
            )
            .await;
            next_reads.push(next);
        }
        let mut call = startup.call_controller(maximum).unwrap();
        assert_eq!(call.maximum(), maximum);
        assert!(call.result().is_none());
        assert_eq!(
            startup.intent().retained_call_count().await,
            sequence as usize - 1
        );
        // The fresh actual startup check precedes allocation. Cancel only its
        // borrowed SQL-wait observer, then resume the same original future.
        let block = control.writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut observer = Box::pin(call.prepare());
        assert!(
            tokio::time::timeout(Duration::from_millis(50), &mut observer)
                .await
                .is_err()
        );
        drop(observer);
        assert!(call.result().is_none());
        assert_eq!(
            startup.intent().retained_call_count().await,
            sequence as usize - 1
        );
        block.rollback().await.unwrap();
        let first = call.prepare().await.unwrap() as *const _ as usize;
        let raw = {
            let ready = call.prepare().await.unwrap();
            assert_eq!(ready as *const _ as usize, first);
            assert_eq!(
                startup.intent().retained_call_count().await,
                sequence as usize
            );
            assert_eq!(ready.received().data().sequence(), sequence);
            remaining("Call source Ready", cut);
            assert_eq!(ready.received().data().scope_id(), host.scope_id());
            assert_eq!(
                ready.received().data().input_sha256(),
                format!("{:x}", sha2::Sha256::digest(host.run().encoded_payload()))
            );
            let raw = std::fs::read(
                reasonbraid_core::repository_root()
                    .unwrap()
                    .join(ready.received().data().work())
                    .join("request.json"),
            )
            .unwrap();
            assert_eq!(raw.len(), ready.request_sources().request_bytes());
            assert_eq!(
                format!("{:x}", sha2::Sha256::digest(&raw)),
                ready.received().data().request_sha256()
            );
            assert!(ready
                .consumer()
                .source_dispatch_server_check_data()
                .is_none());
            assert!(matches!(
                control
                    .node
                    .receive_mailbox_source_completion(ready.consumer())
                    .await,
                Err(MailboxHostError::SourceDispatchIncomplete)
            ));
            raw
        };
        let fixture = control.tls.as_mut().unwrap();
        fixture.expect_ordered_request(sequence, &raw);
        fixture.arm_ordered(sequence);
        if retained_source {
            dispatch::run(&mut call, &control.node, &control.writer, fixture, sequence).await;
        } else {
            let ready = call.result().unwrap().unwrap();
            control
                .node
                .publish_mailbox_source_dispatch(ready.consumer())
                .await
                .unwrap();
            fixture.post_arrived_ordered(sequence);
            let mut receiving = Box::pin(
                control
                    .node
                    .receive_mailbox_source_completion(ready.consumer()),
            );
            let pending = tokio::time::timeout(Duration::from_millis(10), &mut receiving).await;
            dispatch::release_response(fixture, sequence);
            let (was_pending, result) = match pending {
                Err(_) => (true, receiving.as_mut().await),
                Ok(result) => (false, result),
            };
            drop(receiving);
            result.unwrap();
            assert!(was_pending);
        }
        remaining("source completed", cut);
        let ready = call.result().unwrap().unwrap();
        ready.consumer().check_source_completion().await.unwrap();
        assert_eq!(ready.consumer().source_exit_for_test(), Some(0));
        assert_eq!(
            ready.consumer().source_completion_usage_data(),
            Some((1, Some(1), Some(1)))
        );
        captures.push(raw);
        calls.push(call);
    }
    assert_ne!(captures[0], captures[1]);
    remaining("before worker completion", cut);
    let mut unprepared = retained_source.then(|| startup.call_controller(maximum).unwrap());
    if case.accepted_retirement() {
        let mut next = startup.next_step_controller().unwrap();
        next_custody::receive(
            &mut next,
            startup.result().unwrap().unwrap().ready(),
            crate::MailboxHostNextKind::Terminal,
            true,
        )
        .await;
        next_reads.push(next);
    }
    if retained_worker {
        worker_custody::run(&mut calls[1], &control.node, &control.writer).await;
    } else {
        super::worker_terminal::accepted_answer(
            calls[1].result().unwrap().unwrap().consumer(),
            &control.node,
            &super::protected_response::full_answer(),
        )
        .await;
    }
    let consumers: Vec<_> = calls
        .iter()
        .map(|call| call.result().unwrap().unwrap().consumer())
        .collect();
    remaining("worker completed", cut);
    let maxima = sqlx::query_as::<_,(String,i64,i64,i64,i64,i64,i64)>("SELECT call_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes FROM mailbox_host_call_holds ORDER BY call_id").fetch_all(&control.writer).await.unwrap();
    assert_eq!(maxima.len(), 2);
    let saved = if retained_report {
        assert!(matches!(
            startup.known_report_controller(&[]),
            Err(MailboxHostError::CallConflict)
        ));
        let mut report = {
            let actual: Vec<_> = calls.iter().collect();
            startup.known_report_controller(&actual).unwrap()
        };
        assert!(report.result().is_none());
        let saved = if unknown_report {
            let block = control.writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
            let mut observer = Box::pin(report.persist());
            assert!(
                tokio::time::timeout(Duration::from_millis(30), &mut observer)
                    .await
                    .is_err()
            );
            drop(observer);
            assert!(report.result().is_none());
            block.rollback().await.unwrap();
            report.finish_root_cleanup().await.unwrap();
            // The paused first-choice future may hold the phase mutex. Inspect
            // only after explicit cleanup drops that retained observer.
            assert_eq!(
                host.local_phase().await,
                crate::MailboxHostLocalPhase::IntentRecorded
            );
            assert!(matches!(
                report.result(),
                Some(Err(MailboxHostError::Closing))
            ));
            let mut unknown = startup.unknown_report_controller();
            let saved = unknown.assert_unknown_retry_for_test(&control.writer).await;
            assert_eq!(report.retry().await.unwrap(), &saved);
            saved
        } else {
            report
                .assert_storage_retry_for_test(&host, &control.writer)
                .await
        };
        assert!(calls[1].worker_result().unwrap().is_ok());
        assert!(calls
            .iter()
            .all(|call| call.source_result().unwrap().is_ok()));
        saved
    } else {
        control
            .node
            .record_mailbox_host_known_calls(&consumers)
            .await
            .unwrap()
    };
    if unknown_report {
        assert!(matches!(
            saved.report.outcome,
            reasonbraid_core::MailboxOutcome::OutcomeUnknown { .. }
        ));
        assert_eq!(saved.report.usage, None);
    } else {
        assert!(
            matches!(&saved.report.outcome, reasonbraid_core::MailboxOutcome::Answer { body } if body.as_str() == super::protected_response::full_answer())
        );
        assert_eq!(
            saved.report.usage,
            Some(reasonbraid_core::MailboxUsage {
                calls: Some(2),
                input_tokens: Some(2),
                output_tokens: Some(2),
                wall_clock_seconds: None
            })
        );
        expected_root.held.calls = 0;
        expected_root.held.input_tokens = 0;
        expected_root.held.output_tokens = 0;
        expected_root.charged.calls = 2;
        expected_root.charged.input_tokens = 2;
        expected_root.charged.output_tokens = 2;
        expected_root.slots -= 1;
    }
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
        expected_root
    );
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    for call in &calls {
        let ready = call.result().unwrap().unwrap();
        ready.consumer().assert_stopped_native_jobs_for_test(0);
        assert!(ready.consumer().source_completion_failure().is_none());
        assert_eq!(
            ready.source_inputs().local_credential_inputs_phase(),
            crate::MailboxHostCredentialInputsPhase::Closed
        );
    }
    assert!(consumers[0].worker_completion_answer_data().is_none());
    let Some(crate::GuestMailboxAnswer::Answer(answer)) =
        consumers[1].worker_completion_answer_data()
    else {
        panic!("original final Call retains accepted answer after aggregate cleanup");
    };
    assert_eq!(answer.as_str(), super::protected_response::full_answer());
    crate::node::mailbox::host::assert_execution_native_exit(
        startup.result().unwrap().unwrap().ready(),
        0,
    );
    *control.node.state.write().await = NodeState::Offline;
    assert_eq!(
        control
            .node
            .record_mailbox_host_known_calls(&consumers)
            .await
            .unwrap(),
        saved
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
    assert_eq!(sqlx::query_as::<_,(String,i64,i64,i64,i64,i64,i64)>("SELECT call_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes FROM mailbox_host_call_holds ORDER BY call_id").fetch_all(&control.writer).await.unwrap(),maxima);
    assert_eq!(host.monotonic_deadline(), cut);
    drop(consumers);
    if let Some(call) = unprepared.as_mut() {
        assert!(call.result().is_none() && call.source_result().is_none());
        if retained_worker {
            let first = call.complete_worker().await.unwrap_err() as *const _ as usize;
            assert_eq!(
                call.complete_worker().await.unwrap_err() as *const _ as usize,
                first
            );
            assert_eq!(
                call.worker_result().unwrap().unwrap_err() as *const _ as usize,
                first
            );
        } else {
            let first = call.dispatch_and_complete_source().await.unwrap_err() as *const _ as usize;
            assert_eq!(
                call.dispatch_and_complete_source().await.unwrap_err() as *const _ as usize,
                first
            );
            assert_eq!(
                call.source_result().unwrap().unwrap_err() as *const _ as usize,
                first
            );
        }
        call.finish_root_cleanup().await.unwrap();
        assert_eq!(startup.intent().retained_call_count().await, 2);
    }
    for next in &mut next_reads {
        next.finish_root_cleanup().await.unwrap();
    }
    calls[0].finish_root_cleanup().await.unwrap();
    startup.finish_cleanup().await.unwrap();
    assert!(matches!(
        startup.call_controller(maximum),
        Err(MailboxHostError::StartupClosed)
    ));
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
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
    if case.accepted_retirement() {
        accepted_cycle::run(
            accepted_cycle::Acceptance {
                node: &control.node,
                foreign: &control.foreign,
                writer: &control.writer,
                fixture: &control.fixture,
                outbox: &control.outbox,
            },
            &host,
            &saved,
            unknown_report,
        )
        .await;
        assert_eq!(
            startup.start().await.unwrap() as *const _ as usize,
            first_start
        );
        for next in &mut next_reads {
            let first = next.result().unwrap().unwrap() as *const _ as usize;
            assert_eq!(next.receive().await.unwrap() as *const _ as usize, first);
        }
        assert!(matches!(
            startup.next_step_controller(),
            Err(MailboxHostError::StartupClosed)
        ));
        assert!(calls[1].worker_result().unwrap().is_ok());
        assert!(calls
            .iter()
            .all(|call| call.source_result().unwrap().is_ok()));
        assert_eq!(host.monotonic_deadline(), cut);
        assert_eq!(sqlx::query_as::<_,(String,i64,i64,i64,i64,i64,i64)>("SELECT call_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes FROM mailbox_host_call_holds ORDER BY call_id").fetch_all(&control.writer).await.unwrap(), maxima);
    }
    control.writer.close().await;
    println!("retained Call controller witness: two distinct actual SDK Calls with finite original maxima, canceled SQL observers resume without repeated allocation/factory; source Ready needs separate guarded Dispatch, original source0/source0/full65536 answer/worker0/root joins, aggregate once accounting and Offline first-result replay; synthetic pinned fixture only");
}

fn remaining(phase: &str, cut: std::time::Instant) {
    println!(
        "retained Call controller phase={phase}, original_root_remaining_ms={}",
        cut.saturating_duration_since(std::time::Instant::now())
            .as_millis()
    );
}
