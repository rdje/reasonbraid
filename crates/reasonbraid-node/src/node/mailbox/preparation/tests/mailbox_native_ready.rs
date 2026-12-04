//! Native original preparation/Execute/Call/source custody; synthetic TLS only.
use super::*;
use sha2::Digest;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::Path;
mod composed_start;
mod credential;
mod normal_worker;
mod source;
mod tls;

fn private_json(path: &Path, data: &Value) {
    std::fs::write(path, serde_json::to_vec(data).unwrap()).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
}
fn relative(path: &Path) -> String {
    path.strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
#[ignore = "explicit protected publisher assets/mailbox artifact and installed QEMU; file preparation only"]
async fn original_mailbox_ready_uses_real_pinned_file_preparation_and_direct_cleanup() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit repository-relative mailbox artifact required");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for bad_provider in [false, true] {
        run_case(&assets, &artifacts, bad_provider, None).await;
    }
}

#[tokio::test]
#[ignore = "explicit pinned system mailbox assets and installed QEMU; file preparation only"]
async fn original_system_mailbox_ready_preserves_input_and_joins_without_execute() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit repository-relative mailbox artifact required");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_profile(&assets, &artifacts, false, None, false, true).await;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExecutionCase {
    Publish,
    RevokeAfterCheck,
    CancelLocalWait,
    ReceiveCallRefused,
    ReceiveCall,
    SourceInputs,
    SourceInputsCanceled,
    Credential,
    CredentialExpired,
    CredentialCanceled,
    SourceStartup,
    SourceStartupCanceled,
    SourceReady,
    SourceReadyCanceled,
    SourceDispatchDenied,
    SourceDispatchRevoked,
    SourceDispatchCanceled,
    SourceDispatchTls,
    SourceDispatchPair,
    SourceDispatchEpoch,
    SourceDispatchWaitCut,
    SourceDispatchNativePair,
    SourceDispatchNativeEpoch,
    SourceDispatchNativeCanceled,
    SourceDispatchPostWriteCanceled,
    SourceCompletionEof,
    SourceCompletionTls,
    SourceWorkerTerminalCanceled,
    SourceWorkerCompletionTls,
    SourceResponseFull,
    KnownReport,
    KnownReportUnknownUsage,
    KnownReportZeroUsage,
    KnownReportPriorUnknown,
    KnownReportOrdered,
    KnownReportOrderedRegistry,
    KnownReportOrderedController,
    KnownReportOrderedSourceController,
    KnownReportOrderedWorkerController,
    KnownReportOrderedReportController,
    KnownReportOrderedUnknownController,
    KnownReportOrderedUnknownUsage,
    KnownReportOrderedPriorExpired,
    KnownReportOrderedFinalExpired,
    KnownReportOrderedPriorUnknown,
    KnownReportOrderedWriteRetry,
    SourceResponseFullCanceled,
    SourceResponsePartial,
    SourceResponsePartialObserverLost,
    SourceUsageUnknown,
    SourceUsageZero,
    SourceUsageOverInput,
    SourceUsageOverOutput,
    CompletedPolicyChanged,
    CompletedRequestReplaced,
    CompletedSelectedCertificateReplaced,
    CompletedWorkCertificateReplaced,
    CompletedCallIndexChanged,
    CompletedInputOwnerChanged,
    CompletedNodeOffline,
    CompletedSessionTokenChanged,
    CompletedSessionEpochChanged,
}
impl ExecutionCase {
    fn accepted_retirement(self) -> bool {
        matches!(
            self,
            Self::KnownReportOrderedReportController | Self::KnownReportOrderedUnknownController
        )
    }
    fn known_report(self) -> bool {
        matches!(
            self,
            Self::KnownReport
                | Self::KnownReportUnknownUsage
                | Self::KnownReportZeroUsage
                | Self::KnownReportPriorUnknown
                | Self::KnownReportOrdered
                | Self::KnownReportOrderedRegistry
                | Self::KnownReportOrderedController
                | Self::KnownReportOrderedSourceController
                | Self::KnownReportOrderedWorkerController
                | Self::KnownReportOrderedReportController
                | Self::KnownReportOrderedUnknownController
                | Self::KnownReportOrderedUnknownUsage
                | Self::KnownReportOrderedPriorExpired
                | Self::KnownReportOrderedFinalExpired
                | Self::KnownReportOrderedPriorUnknown
                | Self::KnownReportOrderedWriteRetry
        )
    }
    fn ordered_report(self) -> bool {
        matches!(
            self,
            Self::KnownReportOrdered
                | Self::KnownReportOrderedRegistry
                | Self::KnownReportOrderedController
                | Self::KnownReportOrderedSourceController
                | Self::KnownReportOrderedWorkerController
                | Self::KnownReportOrderedReportController
                | Self::KnownReportOrderedUnknownController
                | Self::KnownReportOrderedUnknownUsage
                | Self::KnownReportOrderedPriorExpired
                | Self::KnownReportOrderedFinalExpired
                | Self::KnownReportOrderedPriorUnknown
                | Self::KnownReportOrderedWriteRetry
        )
    }
    fn protected_response(self) -> bool {
        self.known_report()
            || matches!(
                self,
                Self::SourceResponseFull
                    | Self::SourceResponseFullCanceled
                    | Self::SourceResponsePartial
                    | Self::SourceResponsePartialObserverLost
                    | Self::SourceUsageUnknown
                    | Self::SourceUsageZero
                    | Self::SourceUsageOverInput
                    | Self::SourceUsageOverOutput
                    | Self::CompletedPolicyChanged
                    | Self::CompletedRequestReplaced
                    | Self::CompletedSelectedCertificateReplaced
                    | Self::CompletedWorkCertificateReplaced
                    | Self::CompletedCallIndexChanged
                    | Self::CompletedInputOwnerChanged
                    | Self::CompletedNodeOffline
                    | Self::CompletedSessionTokenChanged
                    | Self::CompletedSessionEpochChanged
            )
    }
    fn completed_session_change(self) -> bool {
        matches!(
            self,
            Self::CompletedSessionTokenChanged | Self::CompletedSessionEpochChanged
        )
    }
    fn nullable_usage(self) -> bool {
        matches!(self, Self::SourceUsageUnknown | Self::SourceUsageZero)
    }
    fn over_bound_usage(self) -> bool {
        matches!(
            self,
            Self::SourceUsageOverInput | Self::SourceUsageOverOutput
        )
    }
    fn full_answer(self) -> bool {
        matches!(
            self,
            Self::SourceResponseFull | Self::SourceResponseFullCanceled
        )
    }
    fn partial_response(self) -> bool {
        matches!(
            self,
            Self::SourceResponsePartial | Self::SourceResponsePartialObserverLost
        )
    }
    fn tls_response(self) -> &'static str {
        if matches!(
            self,
            Self::KnownReportOrderedUnknownUsage | Self::KnownReportOrderedWriteRetry
        ) {
            "ordered-two-usage-absent"
        } else if self.ordered_report() {
            "ordered-two"
        } else if self.full_answer() || self == Self::KnownReport {
            "mailbox-ceiling"
        } else if self.partial_response() {
            "partial"
        } else if self == Self::KnownReportUnknownUsage {
            "usage-absent"
        } else if self == Self::SourceUsageUnknown {
            "usage-unknown"
        } else if matches!(self, Self::SourceUsageZero | Self::KnownReportZeroUsage) {
            "usage-zero"
        } else if self == Self::SourceUsageOverInput {
            "usage-over-input"
        } else if self == Self::SourceUsageOverOutput {
            "usage-over-output"
        } else {
            "positive"
        }
    }
    fn receives_call(self) -> bool {
        self.protected_response()
            || matches!(
                self,
                Self::ReceiveCallRefused
                    | Self::ReceiveCall
                    | Self::SourceInputs
                    | Self::SourceInputsCanceled
                    | Self::Credential
                    | Self::CredentialExpired
                    | Self::CredentialCanceled
                    | Self::SourceStartup
                    | Self::SourceStartupCanceled
                    | Self::SourceReady
                    | Self::SourceReadyCanceled
                    | Self::SourceDispatchDenied
                    | Self::SourceDispatchRevoked
                    | Self::SourceDispatchCanceled
                    | Self::SourceDispatchTls
                    | Self::SourceDispatchPostWriteCanceled
                    | Self::SourceCompletionEof
                    | Self::SourceCompletionTls
                    | Self::SourceWorkerTerminalCanceled
                    | Self::SourceWorkerCompletionTls
                    | Self::SourceDispatchPair
                    | Self::SourceDispatchEpoch
                    | Self::SourceDispatchWaitCut
                    | Self::SourceDispatchNativePair
                    | Self::SourceDispatchNativeEpoch
                    | Self::SourceDispatchNativeCanceled
            )
    }
    fn binds_inputs(self) -> bool {
        matches!(self, Self::SourceInputs | Self::SourceInputsCanceled) || self.uses_credential()
    }
    fn uses_credential(self) -> bool {
        matches!(
            self,
            Self::Credential | Self::CredentialExpired | Self::CredentialCanceled
        ) || self.uses_source()
    }
    fn uses_source(self) -> bool {
        self.protected_response()
            || matches!(
                self,
                Self::SourceStartup
                    | Self::SourceStartupCanceled
                    | Self::SourceReady
                    | Self::SourceReadyCanceled
                    | Self::SourceDispatchDenied
                    | Self::SourceDispatchRevoked
                    | Self::SourceDispatchCanceled
                    | Self::SourceDispatchTls
                    | Self::SourceDispatchPostWriteCanceled
                    | Self::SourceCompletionEof
                    | Self::SourceCompletionTls
                    | Self::SourceWorkerTerminalCanceled
                    | Self::SourceWorkerCompletionTls
                    | Self::SourceDispatchPair
                    | Self::SourceDispatchEpoch
                    | Self::SourceDispatchWaitCut
                    | Self::SourceDispatchNativePair
                    | Self::SourceDispatchNativeEpoch
                    | Self::SourceDispatchNativeCanceled
            )
    }
    fn uses_source_dispatch(self) -> bool {
        self.protected_response()
            || matches!(
                self,
                Self::SourceDispatchDenied
                    | Self::SourceDispatchRevoked
                    | Self::SourceDispatchCanceled
                    | Self::SourceDispatchTls
                    | Self::SourceDispatchPostWriteCanceled
                    | Self::SourceCompletionEof
                    | Self::SourceCompletionTls
                    | Self::SourceWorkerTerminalCanceled
                    | Self::SourceWorkerCompletionTls
                    | Self::SourceDispatchPair
                    | Self::SourceDispatchEpoch
                    | Self::SourceDispatchWaitCut
                    | Self::SourceDispatchNativePair
                    | Self::SourceDispatchNativeEpoch
                    | Self::SourceDispatchNativeCanceled
            )
    }
    fn uses_tls(self) -> bool {
        self.protected_response()
            || matches!(
                self,
                Self::SourceDispatchTls
                    | Self::SourceDispatchPostWriteCanceled
                    | Self::SourceCompletionTls
                    | Self::SourceWorkerTerminalCanceled
                    | Self::SourceWorkerCompletionTls
            )
    }
    fn native_dispatch_fence(self) -> bool {
        matches!(
            self,
            Self::SourceDispatchNativePair | Self::SourceDispatchNativeEpoch
        )
    }
    fn refuses_source_dispatch(self) -> bool {
        matches!(
            self,
            Self::SourceDispatchDenied
                | Self::SourceDispatchRevoked
                | Self::SourceDispatchPair
                | Self::SourceDispatchEpoch
                | Self::SourceDispatchWaitCut
                | Self::SourceDispatchNativePair
                | Self::SourceDispatchNativeEpoch
                | Self::SourceDispatchNativeCanceled
        )
    }
}
#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; Execute may query/start VM before joined stop"]
async fn original_mailbox_execution_publication_requires_current_original_and_joins() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::Publish,
        ExecutionCase::RevokeAfterCheck,
        ExecutionCase::CancelLocalWait,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; actual protected system Node startup and joined stop"]
async fn original_system_mailbox_node_start_composes_original_owners() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_profile(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::Publish),
        true,
        true,
    )
    .await;
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; original retained system Call through source Ready"]
async fn original_system_mailbox_controller_retains_call_through_source_ready() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_profile(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::SourceReady),
        true,
        true,
    )
    .await;
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; original system denial and conservative accounting"]
async fn original_system_mailbox_controller_keeps_holds_after_dispatch_denial() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_profile(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::SourceDispatchDenied),
        true,
        true,
    )
    .await;
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; actual composed Node startup and joined stop"]
async fn original_mailbox_node_start_composes_actual_owners_and_serializes_terminal() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::Publish,
        ExecutionCase::RevokeAfterCheck,
        ExecutionCase::CancelLocalWait,
    ] {
        run_case_with_start(&assets, &artifacts, false, Some(case), true).await;
    }
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; actual full-input VM/SDK Call and joined stop"]
async fn original_mailbox_received_call_retains_current_request_and_first_cut() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::ReceiveCallRefused,
        ExecutionCase::ReceiveCall,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; actual system VM/SDK Call without provider dispatch"]
async fn original_system_mailbox_call_retains_protected_request_and_first_cut() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_profile(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::ReceiveCall),
        false,
        true,
    )
    .await;
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; actual original Call/budget/input custody and joined stop"]
async fn original_mailbox_source_inputs_bind_original_budget_and_keep_canceled_claims() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::SourceInputs,
        ExecutionCase::SourceInputsCanceled,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; actual system VM/SDK Call and source input custody"]
async fn original_system_mailbox_source_inputs_bind_budget_without_fixture_trust() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_profile(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::SourceInputs),
        false,
        true,
    )
    .await;
}

async fn receive_request(
    ready: &crate::PreparedMailboxHostReady,
    operator: &crate::PreparedMailboxHostOperatorSources,
    writer: &sqlx::SqlitePool,
    policy_path: &Path,
    policy_data: &Value,
    expected_input: &[u8],
    check_current: bool,
) -> (
    crate::PreparedMailboxHostReceivedCall,
    crate::PreparedMailboxHostRequestSources,
) {
    let received = ready.receive_call().await.unwrap();
    let cut = received.monotonic_deadline();
    assert!(cut <= ready.monotonic_deadline());
    assert_eq!(received.data().sequence(), 1);
    assert_eq!(received.data().scope_id(), ready.data().scope_id());
    assert_eq!(
        received.data().input_sha256(),
        format!("{:x}", sha2::Sha256::digest(expected_input))
    );
    let alias = ready.retained_received_call(1).unwrap();
    assert!(alias.is_same_received_call(&received));
    drop(received);
    alias.check_local().await.unwrap();
    assert!(matches!(
        ready.receive_call().await,
        Err(MailboxHostError::CallCapacity)
    ));
    let (left, right) = tokio::join!(
        alias.prepare_request_sources(operator),
        alias.prepare_request_sources(operator)
    );
    assert_ne!(left.is_ok(), right.is_ok());
    let (request, error) = if let Ok(request) = left {
        (request, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::RequestSourcesClaimed));
    assert_eq!(request.monotonic_deadline(), cut);
    assert_eq!(request.request_bytes() as u64, alias.data().request_bytes());
    // Inspect actual produced bytes independently; this read creates no owner.
    let root = reasonbraid_core::repository_root().unwrap();
    let provider_path = root.join(policy_data["provider_profile"].as_str().unwrap());
    let provider: Value = serde_json::from_slice(&std::fs::read(provider_path).unwrap()).unwrap();
    let raw = std::fs::read(root.join(alias.data().work()).join("request.json")).unwrap();
    assert_eq!(raw.len(), request.request_bytes());
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(&raw)),
        alias.data().request_sha256()
    );
    let body: Value = serde_json::from_slice(&raw).unwrap();
    let user = body["input"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|item| item["role"] == "user")
        .unwrap();
    assert_eq!(
        user["content"][0]["text"].as_str().unwrap().as_bytes(),
        expected_input
    );
    assert_eq!(body["model"], provider["model"]);
    assert_eq!(body["max_output_tokens"], alias.data().output_tokens());
    let retained = alias.retained_request_sources().unwrap();
    assert!(retained.is_same_request_sources(&request));
    drop(request);
    if !check_current {
        return (alias, retained);
    }
    let mut disabled = policy_data.clone();
    disabled["enabled"] = json!(false);
    private_json(policy_path, &disabled);
    assert!(matches!(
        retained.check_local().await,
        Err(MailboxHostError::Budget(_))
    ));
    private_json(policy_path, policy_data);
    retained.check_local().await.unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(retained.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    drop(checking);
    block.rollback().await.unwrap();
    retained.check_local().await.unwrap();
    (alias, retained)
}

async fn assert_received_request(
    ready: &crate::PreparedMailboxHostReady,
    operator: &crate::PreparedMailboxHostOperatorSources,
    writer: &sqlx::SqlitePool,
    policy_path: &Path,
    policy_data: &Value,
    expected_input: &[u8],
) {
    let (alias, retained) = receive_request(
        ready,
        operator,
        writer,
        policy_path,
        policy_data,
        expected_input,
        true,
    )
    .await;
    let cut = retained.monotonic_deadline();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(retained.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    tokio::time::sleep_until(tokio::time::Instant::from_std(
        cut + Duration::from_millis(1),
    ))
    .await;
    block.rollback().await.unwrap();
    let after_wait = checking.await;
    match after_wait {
        Err(MailboxHostError::Source(error)) => {
            eprintln!("mailbox request physical Call check after held SQL: {error:?}");
            assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        }
        Err(MailboxHostError::Expired) => {}
        other => panic!("original Call-cut refusal required after held SQL: {other:?}"),
    }
    assert!(matches!(
        retained.check_local().await,
        Err(MailboxHostError::Expired)
    ));
    assert_eq!(retained.monotonic_deadline(), cut);
    assert!(alias
        .retained_request_sources()
        .unwrap()
        .is_same_request_sources(&retained));
    println!(
        "mailbox original received-request witness: input_bytes={}, request_bytes={}, request_sha256={}, work={}; actual full-input pinned VM/SDK Call, original Node/Ready/operator/request, once claim/capacity refusal, complete aliases/handle loss/current policy revoke/restore/canceled SQLite check and actual SQL held across first Call cut; no credential/source-use/answer/usage/refund proof",
        expected_input.len(), retained.request_bytes(), alias.data().request_sha256(), alias.data().work()
    );
}

async fn prepare_budget_binding(
    intent: &crate::MailboxHostLocalIntent,
) -> crate::PreparedMailboxHostCallSource {
    prepare_budget_binding_with_wall(intent, 40).await
}

async fn prepare_budget_binding_with_wall(
    intent: &crate::MailboxHostLocalIntent,
    wall_clock_seconds: u64,
) -> crate::PreparedMailboxHostCallSource {
    let maximum = HostBudgetLimits::new(
        reasonbraid_core::BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(10),
            output_tokens: Some(2048),
            wall_clock_seconds: Some(wall_clock_seconds),
        },
        2 * 1024 * 1024,
        2 * 1024 * 1024,
    )
    .unwrap();
    let call = intent
        .reserve_local_call(maximum)
        .await
        .unwrap()
        .record_local_intent()
        .await
        .unwrap();
    let binding = call.prepare_source_binding().await.unwrap();
    assert!(call
        .retained_source_binding()
        .unwrap()
        .is_same_source_binding(&binding));
    assert!(matches!(
        call.prepare_source_binding().await,
        Err(MailboxHostError::CallSourceClaimed)
    ));
    binding
}

async fn assert_source_inputs(
    request: &crate::PreparedMailboxHostRequestSources,
    binding: &crate::PreparedMailboxHostCallSource,
    foreign: &crate::PreparedMailboxHostCallSource,
    writer: &sqlx::SqlitePool,
    policy_path: &Path,
    policy_data: &Value,
    case: ExecutionCase,
) {
    use crate::MailboxHostSourceInputsPhase;
    let hold = binding.hold().clone();
    let budget_cut = binding.monotonic_deadline();
    let cut = request.monotonic_deadline().min(budget_cut);
    assert!(!binding.is_same_source_binding(foreign));
    foreign.check_local().await.unwrap();
    assert!(matches!(
        request.prepare_source_inputs(foreign).await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert_eq!(
        request.local_source_inputs_phase(),
        MailboxHostSourceInputsPhase::Unclaimed
    );
    if case == ExecutionCase::SourceInputsCanceled {
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut preparing = Box::pin(request.prepare_source_inputs(binding));
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut preparing)
                .await
                .is_err()
        );
        assert_eq!(
            request.local_source_inputs_phase(),
            MailboxHostSourceInputsPhase::Claimed
        );
        drop(preparing);
        block.rollback().await.unwrap();
        assert!(request.retained_source_inputs().is_none());
        assert!(matches!(
            request.prepare_source_inputs(binding).await,
            Err(MailboxHostError::SourceInputsClaimed)
        ));
        binding.check_local().await.unwrap();
        assert_eq!(binding.hold(), &hold);
        assert_eq!(binding.monotonic_deadline(), budget_cut);
        println!("mailbox original source-input canceled-factory witness: foreign original refused before claims; actual request/budget association claimed before SQLite wait, canceled factory retains no complete alias/no retry, whole original hold and first budget cut; no key/source use/refund");
        return;
    }
    let (left, right) = tokio::join!(
        request.prepare_source_inputs(binding),
        request.prepare_source_inputs(binding)
    );
    assert_ne!(left.is_ok(), right.is_ok());
    let (inputs, error) = if let Ok(inputs) = left {
        (inputs, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::SourceInputsClaimed));
    assert_eq!(inputs.monotonic_deadline(), cut);
    let alias = request.retained_source_inputs().unwrap();
    assert!(alias.is_same_source_inputs(&inputs));
    drop(inputs);
    let startup: Value =
        serde_json::from_slice(&std::fs::read(policy_path.with_file_name("startup.json")).unwrap())
            .unwrap();
    let certificate = policy_path.with_file_name("certificate.pem");
    if startup["version"] == 2 {
        assert_eq!(alias.certificate_bytes(), 0);
        assert!(!certificate.exists());
        let endpoint = alias.prepare_source_endpoint().await.unwrap();
        assert_eq!(endpoint.monotonic_deadline(), cut);
        assert!(endpoint.is_same_source_endpoint(&alias.retained_source_endpoint().unwrap()));
        assert!(matches!(
            alias.prepare_source_endpoint().await,
            Err(MailboxHostError::SourceEndpointClaimed)
        ));
        assert!(matches!(
            alias.prepare_credential_inputs().await,
            Err(MailboxHostError::SourceInputsIncomplete)
        ));
        assert_eq!(
            alias.local_credential_inputs_phase(),
            crate::MailboxHostCredentialInputsPhase::Unclaimed
        );
        assert!(alias.retained_credential_inputs().is_none());
        assert_eq!(binding.hold(), &hold);
        assert_eq!(binding.monotonic_deadline(), budget_cut);
        println!("mailbox system source-input witness: original protected request and budget, original endpoint and cutoff, zero certificate bytes and fixture credential factory unclaimed");
        return;
    }
    assert_eq!(
        alias.certificate_bytes(),
        std::fs::metadata(certificate).unwrap().len() as usize
    );
    let mut disabled = policy_data.clone();
    disabled["enabled"] = json!(false);
    private_json(policy_path, &disabled);
    assert!(matches!(
        alias.check_local().await,
        Err(MailboxHostError::Budget(_))
    ));
    private_json(policy_path, policy_data);
    alias.check_local().await.unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(alias.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    drop(checking);
    block.rollback().await.unwrap();
    alias.check_local().await.unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(alias.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    tokio::time::sleep_until(tokio::time::Instant::from_std(
        cut + Duration::from_millis(1),
    ))
    .await;
    block.rollback().await.unwrap();
    match checking.await {
        Err(MailboxHostError::Source(error)) => {
            eprintln!("mailbox source-input physical check after held SQL: {error:?}");
            assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        }
        Err(MailboxHostError::Expired) => {}
        other => panic!("original source-input cut refusal required: {other:?}"),
    }
    assert!(matches!(
        alias.check_local().await,
        Err(MailboxHostError::Expired)
    ));
    assert!(request
        .retained_source_inputs()
        .unwrap()
        .is_same_source_inputs(&alias));
    assert_eq!(alias.monotonic_deadline(), cut);
    assert_eq!(binding.monotonic_deadline(), budget_cut);
    assert_eq!(binding.hold(), &hold);
    println!("mailbox original source-input witness: actual received request/once original budget/canonical validated body/private certificate; foreign before-claim refusal/concurrent claim/complete aliases/handle loss/current policy/canceled SQLite check/first-cut refusal after SQL wait; full original hold retained, no key/source grant/provider/usage/refund");
}

#[cfg(test)]
async fn run_case(
    assets: &str,
    artifacts: &str,
    bad_provider: bool,
    execution: Option<ExecutionCase>,
) {
    run_case_with_start(assets, artifacts, bad_provider, execution, false).await;
}

#[cfg(test)]
async fn run_case_with_start(
    assets: &str,
    artifacts: &str,
    bad_provider: bool,
    execution: Option<ExecutionCase>,
    composed: bool,
) {
    run_case_with_profile(assets, artifacts, bad_provider, execution, composed, false).await;
}

#[cfg(test)]
async fn run_case_with_profile(
    assets: &str,
    artifacts: &str,
    bad_provider: bool,
    execution: Option<ExecutionCase>,
    composed: bool,
    system: bool,
) {
    let mut fixture = reasonbraid_core::fixture::Fixture::create(
        "mailbox-native-ready",
        if bad_provider {
            "provider-refusal"
        } else {
            "prepared"
        },
    )
    .unwrap();
    if execution.is_some_and(ExecutionCase::receives_call) {
        // This explicit ignored native control produces original custody
        // evidence. Keep its actual input/request/journal for independent reads.
        fixture.retain();
    }
    std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let base = relative(fixture.path());
    for name in ["runtime-attempts", "provider-attempts", "credentials"] {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(fixture.join(name))
            .unwrap();
    }
    // The fixture owns its CA/listener before original startup or key read.
    let mut tls = execution.is_some_and(ExecutionCase::uses_tls).then(|| {
        let case = execution.unwrap();
        if case.protected_response() {
            tls::TlsFixture::start_with_response(fixture.path(), case.tls_response())
        } else {
            tls::TlsFixture::start(fixture.path())
        }
    });
    let fixture_port = tls.as_ref().map_or(4313, tls::TlsFixture::port);
    if execution.is_some_and(ExecutionCase::uses_credential) {
        credential::write_key(&fixture.join("credentials/unopened.key"));
    }
    let profile_id = "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1";
    private_json(
        &fixture.join("runtime.json"),
        &json!({"version":1,"profile":profile_id,
        "assets":assets,"attempts":format!("{base}/runtime-attempts")}),
    );
    private_json(
        &fixture.join("provider.json"),
        &json!({"version":1,"profile":profile_id,
        "endpoint":if system {"https://system.example.invalid/v1/responses"} else {"https://provider.example.invalid/v1/responses"},
        "model":if system {"operator-model"} else if bad_provider {"wrong-mailbox-model"} else {"reasonbraid-probe-model"},
        "credential":{"path":format!("{base}/credentials/unopened.key"),"version":"v1"},
        "attempts":format!("{base}/provider-attempts"),"tls":{"minimum":"1.3","trust":"system"}}),
    );
    if tls.is_none() && !system {
        std::fs::write(fixture.join("certificate.pem"), b"-----BEGIN CERTIFICATE-----\ncontrolled-file-preparation-data\n-----END CERTIFICATE-----\n").unwrap();
        std::fs::set_permissions(
            fixture.join("certificate.pem"),
            std::fs::Permissions::from_mode(0o600),
        )
        .unwrap();
    }
    let (tenant, role, sender, id, key, command) = (
        TenantId::new(),
        AgentRoleId::new(),
        AgentRoleId::new(),
        NodeId::new(),
        RequestId::new(),
        MailboxCommandId::new(),
    );
    // The pinned synthetic SDK requests 2048 output tokens. Keep the original
    // ten-token fixture as a real above-hold refusal, then admit that same
    // fixed request under an explicitly sufficient original finite hold.
    let mut held_resources = resources();
    if execution
        .is_some_and(|case| case.receives_call() && case != ExecutionCase::ReceiveCallRefused)
    {
        held_resources["output_tokens"] = json!(2048);
    }
    if execution.is_some_and(ExecutionCase::ordered_report) {
        held_resources["calls"] = json!(2);
        held_resources["input_tokens"] = json!(20);
        held_resources["output_tokens"] = json!(4096);
        held_resources["wall_clock_seconds"] = json!(80);
    }
    let mut data = policy(tenant, role, sender);
    data["limits"]["per_attempt"] = held_resources.clone();
    data["limits"]["per_root"] = held_resources.clone();
    data["runtime_profile"] = json!(format!("{base}/runtime.json"));
    data["provider_profile"] = json!(format!("{base}/provider.json"));
    let policy_name = format!("{base}/policy.json");
    private_json(&fixture.join("policy.json"), &data);
    let issued = server_now().checked_add_millis(-500).unwrap();
    let expiry = server_now().checked_add_millis(600_000).unwrap();
    let receiving = execution.is_some_and(ExecutionCase::receives_call);
    let body = if execution == Some(ExecutionCase::KnownReportOrderedUnknownController) {
        "actual retained ordered unknown controller".into()
    } else if execution == Some(ExecutionCase::KnownReportOrderedReportController) {
        "actual retained ordered report controller".into()
    } else if execution == Some(ExecutionCase::KnownReportOrderedWorkerController) {
        "actual retained ordered worker controller".into()
    } else if execution == Some(ExecutionCase::KnownReportOrderedSourceController) {
        "actual retained ordered source controller".into()
    } else if execution == Some(ExecutionCase::KnownReportOrderedFinalExpired) {
        // Isolate final-cut admission from the separately checked input ceiling.
        "actual ordered final consumer cutoff".into()
    } else if matches!(
        execution,
        Some(
            ExecutionCase::KnownReportOrderedPriorUnknown
                | ExecutionCase::KnownReportOrderedWriteRetry
        )
    ) {
        "actual ordered first terminal choice".into()
    } else if receiving {
        "\u{1}".repeat(65536)
    } else {
        "actual original native mailbox file preparation".into()
    };
    let frame = json!({"channel_version":9,"result":{"kind":"original","request_id":key,"command":{
        "command_id":command,"input":{"tenant_id":tenant,"message_id":"native-ready","sender_role":sender,"recipient_role":role,
            "kind":"question","body":body,"created_at":issued.checked_add_millis(-1_000).unwrap(),"expires_at":expiry},
        "root":{"root_message_id":"native-ready","input_depth":0,"limits":{"per_attempt":held_resources,"per_root":held_resources,
            "max_reply_depth":1,"max_concurrent":1,"issued_at":issued.checked_add_millis(-1_000).unwrap(),"expires_at":expiry}},
        "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":held_resources,"issued_at":issued,"expires_at":expiry},
        "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}});
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&fixture.join("node.db"), &url, id).await;
    if execution.is_some_and(ExecutionCase::accepted_retirement) {
        node.journal()
            .prepare_mailbox_controller_claim(
                key,
                &crate::MailboxClaimContext {
                    tenant_id: tenant,
                    recipient_role: role,
                    node_id: id.to_string(),
                    lease_epoch: 7,
                },
                server_now(),
            )
            .await
            .unwrap();
    }
    let reader = Journal::open_readonly(fixture.join("node.db"))
        .await
        .unwrap();
    let controller = reader.clone();
    let checks = Arc::new(AtomicUsize::new(0));
    let check_count = checks.clone();
    let policy_for_rpc = fixture.join("policy.json");
    let policy_data = data.clone();
    let rpc_node = node.clone();
    let outbox = Arc::new(composed_start::ReportOutbox::default());
    let rpc_outbox = outbox.clone();
    let foreign = if execution.is_some() {
        Some(open(&fixture.join("foreign.db"), &url, id).await)
    } else {
        None
    };
    let router = Router::new().route("/v1/nodes/mailbox",post(move |request: Request| {
        let frame = frame.clone(); let controller = controller.clone(); let rpc_node=rpc_node.clone();
        let outbox=rpc_outbox.clone();
        let check_count=check_count.clone();let policy_for_rpc=policy_for_rpc.clone();let policy_data=policy_data.clone();
        async move {
            let bytes = to_bytes(request.into_body(),crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let request = MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token,TOKEN);
            assert_eq!(request.as_parts().lease_epoch,7);
            let value = match request.as_parts().operation {
                MailboxWireOperation::Claim{request_id} => { assert_eq!(request_id,key);
                    assert!(controller.mailbox_claim(request_id).await.unwrap().is_some());
                    if execution.is_some_and(ExecutionCase::accepted_retirement) {
                        assert_eq!(controller.mailbox_controller_claim().await.unwrap().unwrap().request_id, request_id);
                    }
                    frame },
                MailboxWireOperation::Receipt{command_id} => { assert_eq!(command_id,command);
                    assert!(controller.mailbox_command(command_id).await.unwrap().is_some());
                    json!({"channel_version":9,"result":{"kind":"received","command_id":command_id,
                        "exposed_at":issued,"received_at":server_now(),"replayed":false}}) },
                MailboxWireOperation::CheckStart{command_id} => { assert_eq!(command_id,command);
                    let index=check_count.fetch_add(1,Ordering::SeqCst);
                    if index==3 {
                        match execution {
                            Some(ExecutionCase::SourceDispatchPair) => {
                                rpc_node.channel().install_mailbox_lease_for_test("controlled-source-replacement-token".into(),7);
                                println!("mailbox actual fresh source CheckStart: original token replaced at same epoch7 after request capture");
                            },
                            Some(ExecutionCase::SourceDispatchEpoch) => {
                                rpc_node.channel().install_mailbox_lease_for_test(TOKEN.into(),8);
                                println!("mailbox actual fresh source CheckStart: original epoch7 replaced by8 with same token after request capture");
                            },
                            _ => {},
                        }
                    }
                    assert_eq!(controller.mailbox_attempt(command).await.unwrap().unwrap().status,
                        if index==0 {ProviderAttemptState::Prepared} else {ProviderAttemptState::Dispatched});
                    assert!(index==0 || execution.is_some(),"fresh execution check is a separate post-marker request");
                    if (index==1 && execution==Some(ExecutionCase::RevokeAfterCheck))
                        || (index==3 && execution==Some(ExecutionCase::SourceDispatchRevoked)) {
                        let mut disabled=policy_data;disabled["enabled"]=json!(false);private_json(&policy_for_rpc,&disabled);
                    }
                    assert!(controller.mailbox_local_hold(command).await.unwrap().is_some());
                    if index==3 && execution==Some(ExecutionCase::SourceDispatchDenied) {
                        json!({"channel_version":9,"result":{"kind":"not_found"}})
                    } else { json!({"channel_version":9,"result":{"kind":"start_checked","command_id":command_id,
                        "tenant_id":tenant,"recipient_role":role,"node_id":id,"lease_epoch":7,"checked_at":server_now(),
                        "handle_authorization_id":AuthorizationRecordId::new(),"send_authorization_id":AuthorizationRecordId::new()}}) } },
                MailboxWireOperation::Report { .. } | MailboxWireOperation::ReportUncertain { .. } =>
                    outbox.reply(&controller, &request).await,
                _ => panic!("unexpected native preparation operation"),
            };
            Json(value)
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let artifacts = artifacts.to_owned();
    let exercise = tokio::spawn(async move {
        let MailboxClaimProgress::Original { original, .. } = node
            .claim_mailbox_delivery(key, &policy_name)
            .await
            .unwrap()
        else {
            panic!("actual original required")
        };
        let prepared = node
            .prepare_mailbox_original(&original, &policy_name)
            .await
            .unwrap();
        let hold = prepared.local_hold().clone();
        let host = node
            .attach_mailbox_host(prepared, &policy_name)
            .await
            .unwrap();
        let expected = host.run().encoded_payload().to_vec();
        let intent = host.record_local_start_intent().await.unwrap();
        let mut input_probe_intent = None;
        let mut bindings = if execution.is_some_and(|case| {
            case.binds_inputs()
                && !(composed && system)
                && !matches!(
                    case,
                    ExecutionCase::KnownReportOrderedPriorExpired
                        | ExecutionCase::KnownReportOrderedController
                        | ExecutionCase::KnownReportOrderedSourceController
                        | ExecutionCase::KnownReportOrderedWorkerController
                        | ExecutionCase::KnownReportOrderedReportController
                        | ExecutionCase::KnownReportOrderedUnknownController
                )
        }) {
            let original = prepare_budget_binding(&intent).await;
            let foreign = foreign.as_ref().unwrap();
            let MailboxClaimProgress::Original {
                original: other, ..
            } = foreign
                .claim_mailbox_delivery(key, &policy_name)
                .await
                .unwrap()
            else {
                panic!("actual foreign original required")
            };
            let prepared = foreign
                .prepare_mailbox_original(&other, &policy_name)
                .await
                .unwrap();
            let attachment = foreign
                .attach_mailbox_host(prepared, &policy_name)
                .await
                .unwrap();
            let other_intent = attachment.record_local_start_intent().await.unwrap();
            let other_binding = prepare_budget_binding(&other_intent).await;
            if execution == Some(ExecutionCase::CompletedInputOwnerChanged) {
                input_probe_intent = Some(other_intent);
            }
            Some((original, other_binding))
        } else {
            None
        };
        let startup_name = format!("{base}/startup.json");
        // This cutoff-crossing case must still be waiting inside SQLite before
        // its five-second busy timeout. Mint the shorter valid original Call
        // lifetime here, never replace a received owner's cutoff later.
        let call_lifetime_ms = if execution == Some(ExecutionCase::SourceDispatchWaitCut) {
            5000
        } else if execution.is_some_and(ExecutionCase::uses_credential) {
            15000
        } else if receiving {
            5000
        } else {
            1000
        };
        let mut startup_data = json!({"version":if system {2} else {1},"profile":"darwin_arm64_serial_mailbox",
            "runtime_profile":format!("{base}/runtime.json"),"provider_profile":format!("{base}/provider.json"),
            "artifacts":artifacts,"host_control_port":4312,
            "startup_lifetime_ms":if execution.is_some_and(ExecutionCase::uses_credential) {30000} else {25000},
            "call_lifetime_ms":call_lifetime_ms});
        if !system {
            startup_data["certificate"] = json!(format!("{base}/certificate.pem"));
            startup_data["fixture_port"] = json!(fixture_port);
        }
        private_json(&fixture.join("startup.json"), &startup_data);
        let mut input_probe = if let Some(other) = input_probe_intent.as_ref() {
            Some(source::prepare_input_association_probe(other, &startup_name).await)
        } else {
            None
        };
        if composed {
            // All physical custody stays in the actual retained host/controllers.
            // Let exact retirement collect the original after registry eviction.
            if execution.is_some_and(ExecutionCase::accepted_retirement) {
                drop(original);
            }
            let writer = sqlx::sqlite::SqlitePoolOptions::new()
                .max_connections(1)
                .connect_with(
                    sqlx::sqlite::SqliteConnectOptions::new().filename(fixture.join("node.db")),
                )
                .await
                .unwrap();
            let control = composed_start::Context {
                node,
                foreign: foreign.unwrap(),
                intent,
                profile: startup_name,
                fixture,
                writer,
                checks,
                bindings,
                policy_data: data,
                tls,
                outbox,
            };
            match (system, execution.unwrap()) {
                (
                    true,
                    case @ (ExecutionCase::SourceReady | ExecutionCase::SourceDispatchDenied),
                ) => Box::pin(control.run_system_call(case)).await,
                (true, _) => Box::pin(control.run_system()).await,
                (false, case) => Box::pin(control.run(case)).await,
            }
            return;
        }
        let writer = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(fixture.join("node.db")),
            )
            .await
            .unwrap();
        let (cut, sources, operator) = if system {
            let startup = intent
                .prepare_local_system_startup(&startup_name)
                .await
                .unwrap();
            let operator = startup.prepare_operator_sources().await.unwrap();
            let cut = startup.monotonic_deadline();
            assert_eq!(operator.monotonic_deadline(), cut);
            let sources = startup.prepare_source_files().await.unwrap();
            assert!(sources.is_same_sources(&startup.retained_source_files().unwrap()));
            assert!(matches!(
                startup.prepare_source_files().await,
                Err(MailboxHostError::SourcesClaimed)
            ));
            (cut, sources, Some(operator))
        } else {
            let startup = intent.prepare_local_startup(&startup_name).await.unwrap();
            let cut = startup.monotonic_deadline();
            if !bad_provider {
                crate::node::mailbox::host::assert_native_operator_sources(&startup, &writer).await;
            }
            let sources = startup.prepare_source_files().await.unwrap();
            (cut, sources, startup.retained_operator_sources())
        };
        let environment = sources.prepare_environment().await.unwrap();
        let channel = environment.prepare_channel().await.unwrap();
        let launch = channel.prepare_launch().await.unwrap();
        let child = launch.start_child().await.unwrap();
        let clock = child.receive_startup_clock().await.unwrap();
        let input = clock.send_startup_input().await.unwrap();
        if bad_provider {
            crate::node::mailbox::host::assert_native_mailbox_ready_refusal(input).await;
            assert_eq!(
                std::fs::read_dir(fixture.join("runtime-attempts"))
                    .unwrap()
                    .count(),
                0
            );
        } else {
            let mut credential_observer = None;
            let mut ready =
                crate::node::mailbox::host::assert_native_mailbox_ready(input, &writer).await;
            assert_eq!(ready.monotonic_deadline(), cut);
            let entries: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            assert_eq!(entries.len(), 1 + usize::from(input_probe.is_some()));
            let work_for_scope = |scope: &str| {
                let matching: Vec<_> = entries
                    .iter()
                    .filter(|path| {
                        let owner: Value = serde_json::from_slice(
                            &std::fs::read(path.join("owner.json")).unwrap(),
                        )
                        .unwrap();
                        owner["scope_id"] == scope
                    })
                    .collect();
                assert_eq!(matching.len(), 1, "one actual runtime for scope");
                matching[0].to_path_buf()
            };
            let work = work_for_scope(ready.data().scope_id());
            if let Some(probe) = &input_probe {
                assert_ne!(probe.ready.data().scope_id(), ready.data().scope_id());
                let other_work = work_for_scope(probe.ready.data().scope_id());
                assert_eq!(
                    std::fs::read(other_work.join("mailbox-input.json")).unwrap(),
                    probe.encoded
                );
                private_json(
                    &fixture.join("input-association-current-guard.json"),
                    &json!({
                        "original_scope":ready.data().scope_id(),"other_scope":probe.ready.data().scope_id(),
                        "original_work":relative(&work),"other_work":relative(&other_work),
                        "original_bytes":expected.len(),"other_bytes":probe.encoded.len(),
                        "original_sha256":format!("{:x}",sha2::Sha256::digest(&expected)),
                        "other_sha256":format!("{:x}",sha2::Sha256::digest(&probe.encoded))
                    }),
                );
            }
            let owner: Value =
                serde_json::from_slice(&std::fs::read(work.join("owner.json")).unwrap()).unwrap();
            assert_eq!(owner["scope_id"], ready.data().scope_id());
            assert_eq!(owner["work"], relative(&work));
            assert_eq!(
                owner["input_sha256"],
                format!("{:x}", sha2::Sha256::digest(&expected))
            );
            assert_eq!(
                std::fs::read(work.join("mailbox-input.json")).unwrap(),
                expected
            );
            let mut disabled = data.clone();
            disabled["enabled"] = json!(false);
            private_json(&fixture.join("policy.json"), &disabled);
            assert!(matches!(
                ready.check_local().await,
                Err(MailboxHostError::Budget(_))
            ));
            private_json(&fixture.join("policy.json"), &data);
            ready.check_local().await.unwrap();
            if let Some(case) = execution {
                let operator = operator.unwrap();
                assert!(matches!(
                    foreign
                        .as_ref()
                        .unwrap()
                        .publish_mailbox_execution(&ready, &operator)
                        .await,
                    Err(MailboxHostError::ForeignOriginal)
                ));
                assert_eq!(
                    ready.local_execution_phase(),
                    crate::MailboxHostExecutionPhase::Unclaimed
                );
                match case {
                    ExecutionCase::CancelLocalWait => {
                        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
                        let mut pending =
                            Box::pin(node.publish_mailbox_execution(&ready, &operator));
                        assert!(
                            tokio::time::timeout(Duration::from_millis(10), &mut pending)
                                .await
                                .is_err()
                        );
                        assert_eq!(
                            ready.local_execution_phase(),
                            crate::MailboxHostExecutionPhase::Claimed
                        );
                        drop(pending);
                        block.rollback().await.unwrap();
                        assert!(ready.execution_server_check_data().is_none());
                        assert!(ready.retained_execution_publication().is_none());
                        assert!(matches!(
                            node.publish_mailbox_execution(&ready, &operator).await,
                            Err(MailboxHostError::ExecutionClaimed)
                        ));
                    }
                    ExecutionCase::RevokeAfterCheck => {
                        assert!(matches!(
                            node.publish_mailbox_execution(&ready, &operator).await,
                            Err(MailboxHostError::Budget(_))
                        ));
                        assert!(matches!(
                            ready.execution_server_check_data().unwrap().result(),
                            crate::MailboxWireMetadataResult::StartChecked { .. }
                        ));
                        assert!(ready.retained_execution_publication().is_none());
                        assert_eq!(
                            ready.local_execution_phase(),
                            crate::MailboxHostExecutionPhase::Claimed
                        );
                        private_json(&fixture.join("policy.json"), &data);
                    }
                    ExecutionCase::Publish
                    | ExecutionCase::ReceiveCallRefused
                    | ExecutionCase::ReceiveCall
                    | ExecutionCase::SourceInputs
                    | ExecutionCase::SourceInputsCanceled
                    | ExecutionCase::Credential
                    | ExecutionCase::CredentialExpired
                    | ExecutionCase::CredentialCanceled
                    | ExecutionCase::SourceStartup
                    | ExecutionCase::SourceStartupCanceled
                    | ExecutionCase::SourceReady
                    | ExecutionCase::SourceReadyCanceled
                    | ExecutionCase::SourceDispatchDenied
                    | ExecutionCase::SourceDispatchRevoked
                    | ExecutionCase::SourceDispatchCanceled
                    | ExecutionCase::SourceDispatchTls
                    | ExecutionCase::SourceDispatchPostWriteCanceled
                    | ExecutionCase::SourceCompletionEof
                    | ExecutionCase::SourceCompletionTls
                    | ExecutionCase::SourceWorkerTerminalCanceled
                    | ExecutionCase::SourceWorkerCompletionTls
                    | ExecutionCase::KnownReport
                    | ExecutionCase::KnownReportUnknownUsage
                    | ExecutionCase::KnownReportZeroUsage
                    | ExecutionCase::KnownReportPriorUnknown
                    | ExecutionCase::KnownReportOrdered
                    | ExecutionCase::KnownReportOrderedRegistry
                    | ExecutionCase::KnownReportOrderedController
                    | ExecutionCase::KnownReportOrderedSourceController
                    | ExecutionCase::KnownReportOrderedWorkerController
                    | ExecutionCase::KnownReportOrderedReportController
                    | ExecutionCase::KnownReportOrderedUnknownController
                    | ExecutionCase::KnownReportOrderedUnknownUsage
                    | ExecutionCase::KnownReportOrderedPriorExpired
                    | ExecutionCase::KnownReportOrderedFinalExpired
                    | ExecutionCase::KnownReportOrderedPriorUnknown
                    | ExecutionCase::KnownReportOrderedWriteRetry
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
                    | ExecutionCase::SourceDispatchPair
                    | ExecutionCase::SourceDispatchEpoch
                    | ExecutionCase::SourceDispatchWaitCut
                    | ExecutionCase::SourceDispatchNativePair
                    | ExecutionCase::SourceDispatchNativeEpoch
                    | ExecutionCase::SourceDispatchNativeCanceled => {
                        let (left, right) = tokio::join!(
                            node.publish_mailbox_execution(&ready, &operator),
                            node.publish_mailbox_execution(&ready, &operator)
                        );
                        assert_ne!(left.is_ok(), right.is_ok());
                        let (published, error) = if let Ok(published) = left {
                            (published, right.unwrap_err())
                        } else {
                            (right.unwrap(), left.unwrap_err())
                        };
                        assert!(matches!(error, MailboxHostError::ExecutionClaimed));
                        assert_eq!(
                            ready.local_execution_phase(),
                            crate::MailboxHostExecutionPhase::Published
                        );
                        assert_eq!(published.monotonic_deadline(), cut);
                        published.check_local().await.unwrap();
                        let alias = ready.retained_execution_publication().unwrap();
                        assert!(alias.is_same_execution_publication(&published));
                        drop(published);
                        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
                        let mut checking = Box::pin(alias.check_local());
                        assert!(
                            tokio::time::timeout(Duration::from_millis(10), &mut checking)
                                .await
                                .is_err()
                        );
                        drop(checking);
                        block.rollback().await.unwrap();
                        alias.check_local().await.unwrap();
                        crate::node::mailbox::host::assert_execution_data_agreement(
                            &alias, &expected,
                        )
                        .await;
                        node.channel().install_mailbox_lease_for_test(
                            "controlled-execution-replacement-token".into(),
                            7,
                        );
                        assert!(matches!(
                            alias.check_local().await,
                            Err(MailboxHostError::Source(_))
                        ));
                        node.channel()
                            .install_mailbox_lease_for_test(TOKEN.into(), 7);
                        assert!(ready
                            .retained_execution_publication()
                            .unwrap()
                            .is_same_execution_publication(&alias));
                        if case == ExecutionCase::ReceiveCall {
                            assert_received_request(
                                &ready,
                                &operator,
                                &writer,
                                &fixture.join("policy.json"),
                                &data,
                                &expected,
                            )
                            .await;
                            if system {
                                let call = ready.retained_received_call(1).unwrap();
                                let root = reasonbraid_core::repository_root().unwrap();
                                assert!(!root
                                    .join(call.data().work())
                                    .join("certificate.pem")
                                    .exists());
                                assert!(!fixture.join("certificate.pem").exists());
                            }
                        } else if case.binds_inputs() {
                            let (binding, foreign_binding) = bindings.take().unwrap();
                            let writer = writer.clone();
                            let policy_path = fixture.join("policy.json");
                            let policy_data = data.clone();
                            let expected = expected.clone();
                            let source_node = node.clone();
                            let source_foreign = foreign.as_ref().unwrap().clone();
                            let source_cleanup_host = (case
                                == ExecutionCase::SourceResponsePartialObserverLost
                                || case.known_report())
                            .then(|| intent.attachment());
                            // Poll the deeper owner independently and join it,
                            // moving/returning the same original Ready object.
                            let (returned, observer, returned_tls, returned_probe) =
                                tokio::spawn(async move {
                                    let (call, request) = receive_request(
                                        &ready,
                                        &operator,
                                        &writer,
                                        &policy_path,
                                        &policy_data,
                                        &expected,
                                        !case.uses_credential() && !system,
                                    )
                                    .await;
                                    if let Some(fixture) = tls.as_mut() {
                                        let root = reasonbraid_core::repository_root().unwrap();
                                        let raw = std::fs::read(
                                            root.join(call.data().work()).join("request.json"),
                                        )
                                        .unwrap();
                                        assert_eq!(raw.len(), request.request_bytes());
                                        assert_eq!(
                                            format!("{:x}", sha2::Sha256::digest(&raw)),
                                            call.data().request_sha256()
                                        );
                                        fixture.expect_request(&raw);
                                    }
                                    let observer = if case.uses_source() && !system {
                                        Some(
                                            source::run(
                                                &request,
                                                &binding,
                                                &foreign_binding,
                                                &writer,
                                                case,
                                                &mut source::Context {
                                                    cleanup_host: source_cleanup_host.as_ref(),
                                                    writer: &writer,
                                                    node: &source_node,
                                                    foreign: &source_foreign,
                                                    policy_path: &policy_path,
                                                    policy_data: &policy_data,
                                                    tls: tls.as_mut(),
                                                    input_probe: input_probe
                                                        .as_ref()
                                                        .map(|probe| &probe.ready),
                                                },
                                            )
                                            .await,
                                        )
                                    } else if case.uses_credential() && system {
                                        Some(
                                            credential::run_system(
                                                &request,
                                                &binding,
                                                &source_node,
                                                case,
                                            )
                                            .await,
                                        )
                                    } else if case.uses_credential() {
                                        Some(
                                            credential::run(
                                                &request,
                                                &binding,
                                                &foreign_binding,
                                                &writer,
                                                &policy_path,
                                                &policy_data,
                                                case,
                                            )
                                            .await,
                                        )
                                    } else {
                                        assert_source_inputs(
                                            &request,
                                            &binding,
                                            &foreign_binding,
                                            &writer,
                                            &policy_path,
                                            &policy_data,
                                            case,
                                        )
                                        .await;
                                        None
                                    };
                                    (ready, observer, tls, input_probe)
                                })
                                .await
                                .unwrap();
                            ready = returned;
                            credential_observer = observer;
                            tls = returned_tls;
                            input_probe = returned_probe;
                        } else if case == ExecutionCase::ReceiveCallRefused {
                            assert!(matches!(
                                ready.receive_call().await,
                                Err(MailboxHostError::StartupData)
                            ));
                            assert!(ready.retained_received_call(1).is_none());
                            assert_eq!(
                                ready.local_call_receive_phase(1).unwrap(),
                                crate::MailboxHostCallReceivePhase::Claimed
                            );
                            assert!(matches!(
                                ready.receive_call().await,
                                Err(MailboxHostError::CallReceiveClaimed)
                            ));
                            let request_work = std::fs::read_dir(fixture.join("provider-attempts"))
                                .unwrap()
                                .next()
                                .unwrap()
                                .unwrap()
                                .path();
                            let request: Value = serde_json::from_slice(
                                &std::fs::read(request_work.join("request.json")).unwrap(),
                            )
                            .unwrap();
                            assert_eq!(request["max_output_tokens"], 2048);
                            assert_eq!(hold.held.output_tokens, 10);
                            println!("mailbox original Call cap refusal: actual pinned SDK request2048 exceeds original hold10; actual receive refuses, no complete alias/retry/request-source owner or credential read");
                        }
                    }
                }
                let source_failure = credential_observer.as_ref().and_then(
                    |inputs: &crate::PreparedMailboxHostSourceInputs| {
                        inputs
                            .retained_credential_inputs()?
                            .retained_consumer()
                            .and_then(|consumer| {
                                if matches!(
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
                                ) {
                                    consumer.source_completion_failure()
                                } else {
                                    consumer.source_dispatch_failure()
                                }
                            })
                    },
                );
                let cleanup = if case.known_report()
                    || matches!(
                        case,
                        ExecutionCase::SourceDispatchPostWriteCanceled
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
                    ) {
                    // The selected control already consumed the actual TLS
                    // wait. Complete/recover this same original root cleanup.
                    host.finish_local_startup_cleanup().await
                } else if let Some(tls) = tls.as_mut() {
                    let inputs = credential_observer.as_ref().unwrap();
                    let consumer = inputs
                        .retained_credential_inputs()
                        .unwrap()
                        .retained_consumer()
                        .unwrap();
                    let release = async {
                        // Observe the real source direct wait while the fixture
                        // still holds its response. This bound does not extend
                        // the fixture's one-second response hold or any cut.
                        let cut = std::time::Instant::now() + Duration::from_millis(500);
                        let exit = loop {
                            let exit = consumer.source_exit_for_test();
                            if exit.is_some() || std::time::Instant::now() >= cut {
                                break exit;
                            }
                            tokio::time::sleep(Duration::from_millis(1)).await;
                        };
                        // Release even on a missed witness; consume original
                        // root cleanup before asserting the observation.
                        let stopped = tls.finish();
                        (exit, stopped)
                    };
                    let (cleanup, (exit, stopped)) =
                        tokio::join!(host.finish_local_startup_cleanup(), release);
                    assert_eq!(
                        exit,
                        Some(1),
                        "actual canceled source joined before fixture response release"
                    );
                    tls::assert_stopped(&stopped.unwrap());
                    cleanup
                } else {
                    host.finish_local_startup_cleanup().await
                };
                if case.completed_session_change() {
                    let consumer = credential_observer
                        .as_ref()
                        .unwrap()
                        .retained_credential_inputs()
                        .unwrap()
                        .retained_consumer()
                        .unwrap();
                    source::assert_session_cleanup(&consumer, cleanup);
                } else if case.over_bound_usage() {
                    assert!(matches!(cleanup, Err(MailboxHostError::Source(error))
                        if error.kind() == std::io::ErrorKind::InvalidData));
                } else if case.partial_response() {
                    let consumer = credential_observer
                        .as_ref()
                        .unwrap()
                        .retained_credential_inputs()
                        .unwrap()
                        .retained_consumer()
                        .unwrap();
                    source::assert_first_cause_cleanup(
                        &consumer,
                        cleanup,
                        case == ExecutionCase::SourceResponsePartial,
                    );
                } else if case == ExecutionCase::SourceCompletionEof {
                    assert!(matches!(cleanup, Err(MailboxHostError::Source(error))
                        if error.kind() == std::io::ErrorKind::UnexpectedEof));
                } else if case.refuses_source_dispatch() {
                    match cleanup {
                        Err(MailboxHostError::Source(error)) => assert_eq!(
                            error.kind(),
                            match case {
                                ExecutionCase::SourceDispatchDenied
                                | ExecutionCase::SourceDispatchNativePair
                                | ExecutionCase::SourceDispatchNativeEpoch
                                | ExecutionCase::SourceDispatchNativeCanceled =>
                                    std::io::ErrorKind::PermissionDenied,
                                ExecutionCase::SourceDispatchWaitCut =>
                                    std::io::ErrorKind::TimedOut,
                                _ => std::io::ErrorKind::Other,
                            }
                        ),
                        other => panic!(
                            "original source refusal must survive joined root cleanup: {other:?}"
                        ),
                    }
                } else {
                    cleanup.unwrap();
                }
                assert_eq!(
                    host.local_startup_cleanup_phase(),
                    crate::MailboxHostStartupCleanupPhase::Joined
                );
                if let Some(inputs) = credential_observer {
                    if case.uses_source() {
                        source::assert_root_closed(&inputs, case, source_failure, tls.as_ref())
                            .await;
                    } else {
                        credential::assert_root_closed(&inputs, case).await;
                    }
                }
                let expected_worker_exit = if case.known_report()
                    || case.full_answer()
                    || matches!(
                        case,
                        ExecutionCase::SourceWorkerTerminalCanceled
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
                } else if case == ExecutionCase::Publish || case.receives_call() {
                    1
                } else {
                    0
                };
                crate::node::mailbox::host::assert_execution_native_exit(
                    &ready,
                    expected_worker_exit,
                );
                assert_eq!(
                    checks.load(Ordering::SeqCst),
                    if case == ExecutionCase::CancelLocalWait {
                        1
                    } else if case == ExecutionCase::SourceDispatchWaitCut {
                        3
                    } else if case.refuses_source_dispatch()
                        || case.uses_tls()
                        || case == ExecutionCase::SourceCompletionEof
                    {
                        4
                    } else if case.binds_inputs() {
                        3
                    } else {
                        2
                    }
                );
                println!("mailbox original execution-publication witness: actual Node/Ready/operator once claim, fresh post-marker central check/current local source gates, same-epoch pair fence, exact native frame/job/first cut/full hold; case={case:?}, actual worker exit={expected_worker_exit}. Published Execute reaches the fixed coordinator; every native job/direct wait consumed. Publication DATA alone establishes no successful VM/SDK/source/provider/paid/accounting result");
            } else if system {
                assert_eq!(
                    ready.local_execution_phase(),
                    crate::MailboxHostExecutionPhase::Unclaimed
                );
                host.finish_local_startup_cleanup().await.unwrap();
                assert_eq!(
                    host.local_startup_cleanup_phase(),
                    crate::MailboxHostStartupCleanupPhase::Joined
                );
                crate::node::mailbox::host::assert_execution_native_exit(&ready, 0);
                assert!(ready.check_local().await.is_err());
                assert!(!fixture.join("certificate.pem").exists());
                println!("mailbox system Ready witness: exact original input and cutoff, direct worker exit 0 and joined cleanup without Execute, fixture CA or key");
            } else {
                crate::node::mailbox::host::assert_native_canceled_mailbox_call_read(ready, &host)
                    .await;
            }
        }
        assert_eq!(
            reader.mailbox_local_hold(command).await.unwrap().unwrap(),
            hold
        );
        assert_eq!(
            reader
                .mailbox_attempt(command)
                .await
                .unwrap()
                .unwrap()
                .status,
            if execution == Some(ExecutionCase::KnownReportPriorUnknown) {
                ProviderAttemptState::OutcomeUnknown
            } else if execution.is_some_and(ExecutionCase::known_report) {
                ProviderAttemptState::Completed
            } else {
                ProviderAttemptState::Dispatched
            }
        );
        assert_eq!(
            std::fs::read_dir(fixture.join("provider-attempts"))
                .unwrap()
                .count(),
            usize::from(receiving)
        );
        assert_eq!(
            fixture.join("credentials/unopened.key").exists(),
            execution.is_some_and(ExecutionCase::uses_credential)
        );
        if let Some(probe) = input_probe.take() {
            assert_eq!(
                probe.ready.local_execution_phase(),
                crate::MailboxHostExecutionPhase::Unclaimed
            );
            probe.host.finish_local_startup_cleanup().await.unwrap();
            assert_eq!(
                probe.host.local_startup_cleanup_phase(),
                crate::MailboxHostStartupCleanupPhase::Joined
            );
            crate::node::mailbox::host::assert_execution_native_exit(&probe.ready, 0);
            assert!(probe.ready.check_local().await.is_err());
            println!("mailbox original input-probe cleanup witness: second actual original input/Ready only, no Execute/source/provider request; actual worker0/root native joins consumed, same full holds/zero reports; other scope={}", probe.ready.data().scope_id());
        }
        writer.close().await;
        println!("mailbox native preparation witness: actual protected publisher/mailbox image pins and installed executable handle, bad_provider={bad_provider}; original receive/hold/fixed child/clock/full input/Ready or actual EOF refusal and direct cleanup. Positive preparation checks exact original input/owner readback; refusal leaves no work. Synthetic key exists only in explicit credential controls; preparation/publication DATA alone grants no provider transport/accounting credit. Cases without Execute perform file preparation only; explicit Execute publication may query/start VM before stop and requires its own current native qualification");
    });
    let result = exercise.await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    result.unwrap();
}
