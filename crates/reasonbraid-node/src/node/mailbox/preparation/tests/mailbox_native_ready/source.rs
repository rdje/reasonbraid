//! Actual original source startup/clock/preparation/Ready and once admission controls.
use super::*;
use crate::MailboxHostCredentialInputsPhase as Phase;
mod completed;
mod completion_current_guards;
mod completion_first_cause;
mod completion_observer_loss;
mod completion_session_guards;
mod dispatch;
mod known;
pub(super) mod ordered;
pub(super) mod ordered_controller;
mod protected_response;
mod ready;
mod worker_terminal;

pub(super) fn assert_session_cleanup(
    consumer: &crate::PreparedMailboxHostConsumer,
    result: Result<(), MailboxHostError>,
) {
    completion_session_guards::assert_cleanup(consumer, result);
}

pub(super) fn assert_first_cause_cleanup(
    consumer: &crate::PreparedMailboxHostConsumer,
    result: Result<(), MailboxHostError>,
    expired: bool,
) {
    completion_first_cause::assert_cleanup(consumer, result, expired);
}

pub(super) struct Context<'a> {
    pub cleanup_host: Option<&'a crate::MailboxHostAttachment>,
    pub writer: &'a sqlx::SqlitePool,
    pub node: &'a crate::Node,
    pub foreign: &'a crate::Node,
    pub policy_path: &'a Path,
    pub policy_data: &'a Value,
    pub tls: Option<&'a mut tls::TlsFixture>,
    pub input_probe: Option<&'a crate::PreparedMailboxHostReady>,
}

pub(super) struct InputAssociationProbe {
    pub host: crate::MailboxHostAttachment,
    pub ready: crate::PreparedMailboxHostReady,
    pub encoded: Vec<u8>,
}

pub(super) async fn prepare_input_association_probe(
    intent: &crate::MailboxHostLocalIntent,
    profile: &str,
) -> InputAssociationProbe {
    let host = intent.attachment();
    let encoded = host.run().encoded_payload().to_vec();
    let startup = intent.prepare_local_startup(profile).await.unwrap();
    let _operator = startup.prepare_operator_sources().await.unwrap();
    let sources = startup.prepare_source_files().await.unwrap();
    let environment = sources.prepare_environment().await.unwrap();
    let channel = environment.prepare_channel().await.unwrap();
    let launch = channel.prepare_launch().await.unwrap();
    let child = launch.start_child().await.unwrap();
    let clock = child.receive_startup_clock().await.unwrap();
    let input = clock.send_startup_input().await.unwrap();
    input.check_local().await.unwrap();
    let ready = input.receive_ready().await.unwrap();
    ready.check_local().await.unwrap();
    assert_eq!(ready.data().scope_id(), host.scope_id());
    assert_eq!(
        ready.local_execution_phase(),
        crate::MailboxHostExecutionPhase::Unclaimed
    );
    InputAssociationProbe {
        host,
        ready,
        encoded,
    }
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; original source startup/clock and joined native custody"]
async fn original_mailbox_source_startup_clock_and_canceled_constructor_keep_custody() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::SourceStartup,
        ExecutionCase::SourceStartupCanceled,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

fn claimed(error: MailboxHostError) {
    match error {
        MailboxHostError::Source(error) => {
            assert_eq!(error.kind(), std::io::ErrorKind::Other);
            assert_eq!(
                error.to_string(),
                "original source registry already claimed"
            );
        }
        other => panic!("original source registry once claim required: {other:?}"),
    }
}

fn remaining(inputs: &crate::PreparedMailboxHostSourceInputs, stage: &str) {
    eprintln!(
        "original source {stage}: remaining_ms={}",
        inputs
            .monotonic_deadline()
            .saturating_duration_since(std::time::Instant::now())
            .as_millis()
    );
}

pub(super) async fn run(
    request: &crate::PreparedMailboxHostRequestSources,
    binding: &crate::PreparedMailboxHostCallSource,
    foreign: &crate::PreparedMailboxHostCallSource,
    writer: &sqlx::SqlitePool,
    case: ExecutionCase,
    context: &mut Context<'_>,
) -> crate::PreparedMailboxHostSourceInputs {
    assert!(matches!(
        request.prepare_source_inputs(foreign).await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    let inputs = request.prepare_source_inputs(binding).await.unwrap();
    let cut = inputs.monotonic_deadline();
    assert_eq!(
        cut,
        request
            .monotonic_deadline()
            .min(binding.monotonic_deadline())
    );
    remaining(&inputs, "inputs");
    let endpoint = inputs.prepare_source_endpoint().await.unwrap();
    assert_eq!(endpoint.monotonic_deadline(), cut);
    assert!(inputs
        .retained_source_endpoint()
        .unwrap()
        .is_same_source_endpoint(&endpoint));
    assert!(matches!(
        inputs.prepare_source_endpoint().await,
        Err(MailboxHostError::SourceEndpointClaimed)
    ));
    drop(endpoint); // Constructor must derive retained actual custody itself.
    remaining(&inputs, "endpoint");
    let credential = inputs.prepare_credential_inputs().await.unwrap();
    assert_eq!(credential.monotonic_deadline(), cut);
    remaining(&inputs, "key");
    let count = credential.prepare_consumer_sources().await.unwrap();
    credential.prepare_consumer_environment().await.unwrap();
    remaining(&inputs, "environment");
    assert!(credential.retained_consumer().is_none());
    if case == ExecutionCase::SourceStartupCanceled {
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut preparing = Box::pin(credential.prepare_consumer());
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut preparing)
                .await
                .is_err()
        );
        drop(preparing);
        block.rollback().await.unwrap();
        assert!(credential.retained_consumer().is_none());
        credential.assert_no_native_consumer_for_test();
        claimed(credential.prepare_consumer().await.unwrap_err());
        assert_eq!(credential.monotonic_deadline(), cut);
        println!("mailbox original source canceled-constructor witness: actual endpoint/key/{count} fixed files/untouched builder, source registry claimed before SQLite wait; dropped observer has no completed consumer and cannot retry; original root retains key/empty job registry for drain, no source child/grant");
        return inputs;
    }
    let consumer = credential.prepare_consumer().await.unwrap();
    remaining(&inputs, "native startup");
    claimed(credential.prepare_consumer().await.unwrap_err());
    assert_eq!(consumer.monotonic_deadline(), cut);
    let alias = credential.retained_consumer().unwrap();
    assert!(alias.is_same_consumer(&consumer));
    drop(consumer);
    // The actual native source owns this original key cell's first stdin loan.
    assert!(matches!(
        credential.prepare_credential_stdin(),
        Err(MailboxHostError::CredentialInputsClaimed)
    ));
    alias.receive_clock().await.unwrap();
    remaining(&inputs, "clock");
    match alias.receive_clock().await {
        Err(MailboxHostError::Source(error)) => {
            assert_eq!(error.kind(), std::io::ErrorKind::Other);
            assert_eq!(error.to_string(), "source clock job already attempted");
        }
        other => panic!("original source clock once claim required: {other:?}"),
    }
    assert_eq!(inputs.monotonic_deadline(), cut);
    if case.uses_source_dispatch()
        || matches!(
            case,
            ExecutionCase::SourceReady | ExecutionCase::SourceReadyCanceled
        )
    {
        ready::run(&alias, &inputs, writer, case).await;
        if case.uses_source_dispatch() {
            dispatch::run(&alias, writer, context, case).await;
            if case == ExecutionCase::SourceResponsePartial {
                completion_first_cause::expired(&alias, request, context.node).await;
            }
            if case == ExecutionCase::SourceDispatchWaitCut {
                let first = alias.source_dispatch_failure().unwrap();
                assert!(matches!(
                    request.check_local().await,
                    Err(MailboxHostError::Expired)
                ));
                assert!(Arc::ptr_eq(
                    &first,
                    &alias.source_dispatch_failure().unwrap()
                ));
                println!("mailbox original SQL-cut first cause: fresh original request now reports Expired; original publication still retains its earlier physical Call TimedOut");
            }
        }
        return inputs;
    }
    println!("mailbox original source startup witness: actual original Node/Call/input/budget/endpoint/key/{count} fixed files/builder, retained native source uses first stdin loan and publishes three roles; complete constructor/alias loss/once clock uses original first cut. No source preparation/Ready/grant/key-value consumption/provider/accounting credit");
    inputs
}

pub(super) async fn assert_root_closed(
    inputs: &crate::PreparedMailboxHostSourceInputs,
    case: ExecutionCase,
    first: Option<Arc<MailboxHostError>>,
    tls_fixture: Option<&tls::TlsFixture>,
) {
    assert_eq!(inputs.local_credential_inputs_phase(), Phase::Closed);
    let credential = inputs.retained_credential_inputs().unwrap();
    assert!(matches!(
        credential.check_local().await,
        Err(MailboxHostError::CredentialInputsClosed)
    ));
    if case == ExecutionCase::SourceStartupCanceled {
        credential.assert_no_native_consumer_for_test();
        assert!(credential.retained_consumer().is_none());
        assert!(matches!(
            credential.prepare_credential_stdin(),
            Err(MailboxHostError::CredentialInputsClosed)
        ));
    } else {
        let expected_exit = if case.known_report()
            || case.full_answer()
            || case.nullable_usage()
            || case.over_bound_usage()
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
            ) {
            0
        } else if case.uses_tls()
            || case == ExecutionCase::SourceDispatchWaitCut
            || case == ExecutionCase::SourceCompletionEof
        {
            1
        } else if case.uses_source_dispatch()
            || matches!(
                case,
                ExecutionCase::SourceReady | ExecutionCase::SourceReadyCanceled
            )
        {
            0
        } else {
            1
        };
        credential
            .retained_consumer()
            .unwrap()
            .assert_stopped_native_jobs_for_test(expected_exit);
        println!("mailbox original source direct-wait witness: actual native source exit={expected_exit}, case={case:?}");
        if case.nullable_usage() {
            let consumer = credential.retained_consumer().unwrap();
            assert!(consumer.check_source_completion().await.is_err());
            assert!(consumer.source_completion_failure().is_none());
            completed::assert_report(&consumer, tls_fixture.unwrap());
            assert!(consumer.worker_completion_answer_data().is_none());
            println!("mailbox original nullable historical witness: key Closed/all root native joins consumed; original nullable/zero usage DATA unchanged after current agreement refuses, no worker answer/report/credit/refund");
        }
        if case.known_report()
            || case == ExecutionCase::SourceWorkerCompletionTls
            || case == ExecutionCase::SourceResponseFull
            || case == ExecutionCase::CompletedPolicyChanged
            || case == ExecutionCase::CompletedRequestReplaced
            || case == ExecutionCase::CompletedSelectedCertificateReplaced
            || case == ExecutionCase::CompletedWorkCertificateReplaced
            || case == ExecutionCase::CompletedCallIndexChanged
            || case == ExecutionCase::CompletedInputOwnerChanged
            || case == ExecutionCase::CompletedNodeOffline
            || case == ExecutionCase::CompletedSessionTokenChanged
            || case == ExecutionCase::CompletedSessionEpochChanged
        {
            let consumer = credential.retained_consumer().unwrap();
            assert!(consumer.check_worker_completion().await.is_err());
            assert!(consumer.worker_completion_failure().is_none());
            let Some(crate::GuestMailboxAnswer::Answer(body)) =
                consumer.worker_completion_answer_data()
            else {
                panic!("accepted worker answer DATA must survive key/root cleanup");
            };
            let expected = if matches!(
                case,
                ExecutionCase::SourceResponseFull | ExecutionCase::KnownReport
            ) {
                protected_response::full_answer()
            } else {
                "reasonbraid synthetic startup response".into()
            };
            assert_eq!(body.as_str(), expected);
            println!("mailbox original worker historical receipt witness: key Closed/all original jobs joined; current completion refuses, previously accepted exact answer DATA remains, no rewritten first failure or continuing grant");
        }
        if case == ExecutionCase::SourceDispatchPostWriteCanceled {
            assert!(matches!(
                credential
                    .retained_consumer()
                    .unwrap()
                    .check_source_dispatch()
                    .await,
                Err(MailboxHostError::SourceDispatchIncomplete)
            ));
        }
        if case.over_bound_usage()
            || matches!(
                case,
                ExecutionCase::SourceCompletionEof
                    | ExecutionCase::SourceResponsePartial
                    | ExecutionCase::SourceResponsePartialObserverLost
            )
        {
            let consumer = credential.retained_consumer().unwrap();
            let Err(MailboxHostError::SourceCompletionFailed(retained)) =
                consumer.check_source_completion().await
            else {
                panic!("original completion first failure required after root join");
            };
            assert!(Arc::ptr_eq(first.as_ref().unwrap(), &retained));
        }
        if case.uses_source_dispatch() {
            dispatch::assert_closed(
                &credential.retained_consumer().unwrap(),
                case,
                first,
                tls_fixture,
            );
        }
        assert!(matches!(
            credential.prepare_credential_stdin(),
            Err(MailboxHostError::CredentialInputsClaimed)
        ));
    }
    println!("mailbox original source root-cleanup witness: actual registered native source/clock/preparation/Ready/drain handles and direct source wait consumed before key cell Closed, or canceled constructor with no source constructed; historical alias grants no liveness/source use/refund; case={case:?}");
}
