//! Joined source/worker history remains DATA when current policy or files refuse.
use super::*;

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; current policy after actual source0/worker0"]
async fn original_mailbox_current_policy_refuses_after_source_and_worker_join() {
    super::protected_response::native(ExecutionCase::CompletedPolicyChanged).await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; current request identity after actual source0/worker0"]
async fn original_mailbox_current_request_equal_bytes_cannot_replace_original_file() {
    super::protected_response::native(ExecutionCase::CompletedRequestReplaced).await;
}

fn policy_refused(label: &str, result: Result<(), MailboxHostError>) {
    match result {
        Err(MailboxHostError::Budget(error)) => assert!(
            matches!(
                error.as_ref(),
                crate::MailboxBudgetError::Refused(crate::MailboxBudgetRefusal::InputMismatch)
            ),
            "{label} must name disabled policy input refusal: {error:?}"
        ),
        other => panic!("{label} must refuse current disabled policy: {other:?}"),
    }
}

fn answer(consumer: &crate::PreparedMailboxHostConsumer) -> Option<&str> {
    match consumer.worker_completion_answer_data()? {
        crate::GuestMailboxAnswer::Answer(body) => Some(body.as_str()),
        _ => None,
    }
}

pub(super) async fn run(consumer: &crate::PreparedMailboxHostConsumer, context: &mut Context<'_>) {
    let cut = consumer.monotonic_deadline();
    super::completed::positive(consumer, context).await;
    super::worker_terminal::accepted(consumer, context.node).await;
    let report = consumer.source_completion_response_data().unwrap();
    let usage = consumer.source_completion_usage_data().unwrap();
    let original_answer = answer(consumer).unwrap();
    assert_eq!(original_answer, "reasonbraid synthetic startup response");
    eprintln!(
        "joined current-policy witness: original_remaining_ms={}",
        cut.saturating_duration_since(std::time::Instant::now())
            .as_millis()
    );
    let mut disabled = context.policy_data.clone();
    disabled["enabled"] = json!(false);
    private_json(context.policy_path, &disabled);
    let source = consumer.check_source_completion().await;
    let worker = consumer.check_worker_completion().await;
    let retained_report = consumer.source_completion_response_data() == Some(report);
    let retained_usage = consumer.source_completion_usage_data() == Some(usage);
    let retained_answer = answer(consumer) == Some(original_answer);
    let no_failure = consumer.source_completion_failure().is_none()
        && consumer.worker_completion_failure().is_none();
    // Restore before asserting even an unexpected refusal/result; actual root
    // cleanup must not inherit the test's deliberately disabled policy.
    private_json(context.policy_path, context.policy_data);
    policy_refused("source completion", source);
    policy_refused("worker completion", worker);
    assert!(retained_report && retained_usage && retained_answer && no_failure,
        "disabled-policy historical observations: report={retained_report}, usage={retained_usage}, answer={retained_answer}, no_failure={no_failure}");
    consumer.check_source_completion().await.unwrap();
    consumer.check_worker_completion().await.unwrap();
    assert!(consumer.source_completion_failure().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    assert_eq!(consumer.monotonic_deadline(), cut);
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(matches!(
        context
            .node
            .receive_mailbox_worker_completion(consumer)
            .await,
        Err(MailboxHostError::WorkerCompletionClaimed)
    ));
    println!("mailbox original joined current-policy witness: actual original source0/worker0/read/native joins and accepted report/answer precede disabled local policy; both current completions refuse exact Budget Refused(InputMismatch), historical response/usage/answer unchanged/no invented first failure; policy restored and same original checks recover under unchanged first cut/once claims, no new Dispatch/hold/provider work/report/charge/refund; actual root cleanup/key closure follows");
}

fn request_identity_refused(label: &str, result: Result<(), MailboxHostError>) {
    match result {
        Err(MailboxHostError::Source(error)) => {
            assert_eq!(error.kind(), std::io::ErrorKind::InvalidData, "{label}");
            let message = error.to_string();
            assert!(
                message.starts_with("original mailbox request ") && message.contains("identity"),
                "{label} must name actual request identity: {message}"
            );
        }
        other => panic!("{label} must refuse original request identity: {other:?}"),
    }
}

pub(super) async fn request_replaced(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
) {
    use std::io::Write;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let cut = consumer.monotonic_deadline();
    super::completed::positive(consumer, context).await;
    super::worker_terminal::accepted(consumer, context.node).await;
    let report = consumer.source_completion_response_data().unwrap();
    let usage = consumer.source_completion_usage_data().unwrap();
    let original_answer = answer(consumer).unwrap();
    let fixture = context.policy_path.parent().unwrap();
    let entries: Vec<_> = std::fs::read_dir(fixture.join("provider-attempts"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1, "exact actual original provider work");
    let path = entries[0].join("request.json");
    let previous = entries[0].join("request-before-current-guard.json");
    assert!(!previous.exists());
    let before = std::fs::metadata(&path).unwrap();
    assert!(before.is_file() && before.len() <= 2 * 1024 * 1024);
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(
        bytes,
        std::fs::read(fixture.join("expected-request.json")).unwrap()
    );
    std::fs::rename(&path, &previous).unwrap();
    let mut replacement = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .unwrap();
    replacement.write_all(&bytes).unwrap();
    replacement.sync_all().unwrap();
    drop(replacement);
    let after = std::fs::metadata(&path).unwrap();
    assert_eq!(before.dev(), after.dev());
    assert_ne!(before.ino(), after.ino());
    assert_eq!(after.mode() & 0o777, 0o600);
    assert_eq!(bytes, std::fs::read(&path).unwrap());
    assert_eq!(bytes, std::fs::read(&previous).unwrap());
    let digest = format!("{:x}", sha2::Sha256::digest(&bytes));
    private_json(
        &fixture.join("request-current-guard.json"),
        &json!({
            "request": relative(&path), "previous": relative(&previous),
            "bytes":bytes.len(), "sha256":digest,
            "device":before.dev(), "old_inode":before.ino(), "new_inode":after.ino()
        }),
    );
    let source = consumer.check_source_completion().await;
    let worker = consumer.check_worker_completion().await;
    request_identity_refused("source completion", source);
    request_identity_refused("worker completion", worker);
    assert_eq!(consumer.source_completion_response_data(), Some(report));
    assert_eq!(consumer.source_completion_usage_data(), Some(usage));
    assert_eq!(answer(consumer), Some(original_answer));
    assert!(consumer.source_completion_failure().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    assert_eq!(consumer.monotonic_deadline(), cut);
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(matches!(
        context
            .node
            .receive_mailbox_worker_completion(consumer)
            .await,
        Err(MailboxHostError::WorkerCompletionClaimed)
    ));
    println!("mailbox original joined current-request witness: actual source0/worker0/original accepted report+answer precede byte-identical named request replacement; same volume/different inode/private0600/exact original POST bytes retained, both current completions refuse Source InvalidData/request identity; source extent/digest/usage/answer unchanged/no invented first failure/same cut/spent claims, no new owner/work/Dispatch/hold/report/charge/refund; original and replacement retained for root/native/key cleanup readback");
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; selected certificate after actual source0/worker0"]
async fn original_mailbox_current_certificate_selected_equal_bytes_cannot_replace_original() {
    super::protected_response::native(ExecutionCase::CompletedSelectedCertificateReplaced).await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; work certificate after actual source0/worker0"]
async fn original_mailbox_current_certificate_work_equal_bytes_cannot_replace_original() {
    super::protected_response::native(ExecutionCase::CompletedWorkCertificateReplaced).await;
}

pub(super) async fn certificate_replaced(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
    case: ExecutionCase,
) {
    use std::io::{ErrorKind, Write};
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let cut = consumer.monotonic_deadline();
    super::completed::positive(consumer, context).await;
    super::worker_terminal::accepted(consumer, context.node).await;
    let report = consumer.source_completion_response_data().unwrap();
    let usage = consumer.source_completion_usage_data().unwrap();
    let original_answer = answer(consumer).unwrap();
    let fixture = context.policy_path.parent().unwrap();
    let selected = fixture.join("certificate.pem");
    let entries: Vec<_> = std::fs::read_dir(fixture.join("provider-attempts"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1, "exact actual original provider work");
    let work = entries[0].join("certificate.pem");
    let (path, kind, expected_kind, expected_message) = match case {
        ExecutionCase::CompletedSelectedCertificateReplaced => (
            &selected,
            "selected",
            ErrorKind::InvalidInput,
            "invalid protected operator configuration source",
        ),
        ExecutionCase::CompletedWorkCertificateReplaced => (
            &work,
            "work",
            ErrorKind::InvalidData,
            "bound private mailbox work certificate required",
        ),
        _ => panic!("fixed selected/work certificate control required"),
    };
    let previous = path.with_file_name("certificate-before-current-guard.pem");
    assert!(!previous.exists());
    let before = std::fs::metadata(path).unwrap();
    assert!(before.is_file() && (1..=4096).contains(&before.len()));
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(bytes, std::fs::read(&selected).unwrap());
    assert_eq!(bytes, std::fs::read(&work).unwrap());
    assert_eq!(
        bytes,
        std::fs::read(fixture.join("fixture-tls/certificate.pem")).unwrap()
    );
    std::fs::rename(path, &previous).unwrap();
    let mut replacement = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    replacement.write_all(&bytes).unwrap();
    replacement.sync_all().unwrap();
    drop(replacement);
    let after = std::fs::metadata(path).unwrap();
    assert_eq!(before.dev(), after.dev());
    assert_ne!(before.ino(), after.ino());
    assert_eq!(after.mode() & 0o777, 0o600);
    assert_eq!(bytes, std::fs::read(path).unwrap());
    assert_eq!(bytes, std::fs::read(&previous).unwrap());
    private_json(
        &fixture.join("certificate-current-guard.json"),
        &json!({
            "kind":kind, "certificate":relative(path), "previous":relative(&previous),
            "bytes":bytes.len(), "sha256":format!("{:x}", sha2::Sha256::digest(&bytes)),
            "device":before.dev(), "old_inode":before.ino(), "new_inode":after.ino()
        }),
    );
    for (label, result) in [
        (
            "source completion",
            consumer.check_source_completion().await,
        ),
        (
            "worker completion",
            consumer.check_worker_completion().await,
        ),
    ] {
        match result {
            Err(MailboxHostError::Source(error)) => {
                assert_eq!(error.kind(), expected_kind, "{label}/{kind}");
                assert_eq!(error.to_string(), expected_message, "{label}/{kind}");
            }
            other => panic!("{label} must refuse actual {kind} certificate: {other:?}"),
        }
    }
    assert_eq!(consumer.source_completion_response_data(), Some(report));
    assert_eq!(consumer.source_completion_usage_data(), Some(usage));
    assert_eq!(answer(consumer), Some(original_answer));
    assert!(consumer.source_completion_failure().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    assert_eq!(consumer.monotonic_deadline(), cut);
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(matches!(
        context
            .node
            .receive_mailbox_worker_completion(consumer)
            .await,
        Err(MailboxHostError::WorkerCompletionClaimed)
    ));
    println!("mailbox original joined current-certificate witness: kind={kind}; actual source0/worker0/original accepted report+answer precede same-byte named certificate replacement; same volume/different inode/private0600/exact original certificate bytes retained, both current completions refuse exact Source {expected_kind:?}/{expected_message}; historical source extent/digest/usage/answer unchanged/no invented first failure/same cut/spent claims, no new owner/work/Dispatch/hold/report/charge/refund; original and replacement retained for root/native/key cleanup readback");
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original completed Call index association"]
async fn original_mailbox_current_call_index_cannot_replace_original_received_association() {
    super::protected_response::native(ExecutionCase::CompletedCallIndexChanged).await;
}

pub(super) async fn call_index_changed(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
) {
    let cut = consumer.monotonic_deadline();
    super::completed::positive(consumer, context).await;
    super::worker_terminal::accepted(consumer, context.node).await;
    let report = consumer.source_completion_response_data().unwrap();
    let usage = consumer.source_completion_usage_data().unwrap();
    let original_answer = answer(consumer).unwrap();
    consumer
        .assert_completed_call_index_refused_for_test()
        .await;
    consumer.check_source_completion().await.unwrap();
    consumer.check_worker_completion().await.unwrap();
    assert_eq!(consumer.source_completion_response_data(), Some(report));
    assert_eq!(consumer.source_completion_usage_data(), Some(usage));
    assert_eq!(answer(consumer), Some(original_answer));
    assert!(consumer.source_completion_failure().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    assert_eq!(consumer.monotonic_deadline(), cut);
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(matches!(
        context
            .node
            .receive_mailbox_worker_completion(consumer)
            .await,
        Err(MailboxHostError::WorkerCompletionClaimed)
    ));
    println!("mailbox original joined current-Call witness: actual source0/worker0 and accepted original DATA precede fixed wrong-index private alias probe; same actual original Call slot/DATA/source jobs/cut, received index1 changed only on probe to absent2; both current completions CallReceiveIncomplete, historical report/usage/answer/no first failures unchanged; untouched original current checks still pass/same cut/spent claims, no new owner/registry mutation/work/Dispatch/hold/report/refund; actual root/native/key cleanup follows");
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; actual foreign sent-input association after source0/worker0"]
async fn original_mailbox_current_input_other_actual_sent_slot_cannot_replace_original() {
    super::protected_response::native(ExecutionCase::CompletedInputOwnerChanged).await;
}

pub(super) async fn input_owner_changed(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
) {
    let cut = consumer.monotonic_deadline();
    super::completed::positive(consumer, context).await;
    super::worker_terminal::accepted(consumer, context.node).await;
    let report = consumer.source_completion_response_data().unwrap();
    let usage = consumer.source_completion_usage_data().unwrap();
    let original_answer = answer(consumer).unwrap();
    consumer
        .assert_completed_input_owner_refused_for_test(context.input_probe.unwrap())
        .await;
    consumer.check_source_completion().await.unwrap();
    consumer.check_worker_completion().await.unwrap();
    assert_eq!(consumer.source_completion_response_data(), Some(report));
    assert_eq!(consumer.source_completion_usage_data(), Some(usage));
    assert_eq!(answer(consumer), Some(original_answer));
    assert!(consumer.source_completion_failure().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    assert_eq!(consumer.monotonic_deadline(), cut);
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(matches!(
        context
            .node
            .receive_mailbox_worker_completion(consumer)
            .await,
        Err(MailboxHostError::WorkerCompletionClaimed)
    ));
    println!("mailbox original joined current-input witness: actual original source0/worker0/accepted DATA and second actual public sent-input/Ready owner precede private alias substitution of only the input slot; original clock/Call/source jobs/cut retained, other input itself current; direct input InputIncomplete; both current completions ReadyIncomplete, historical report/usage/answer/no first failures unchanged; untouched original current checks still pass/same cut/spent claims, no fake slot/owner/registry mutation/new Execute/provider work/Dispatch/hold/report/refund; both actual root/native cleanup scopes follow");
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; current Node state/foreign owner after actual source0/worker0"]
async fn original_mailbox_current_node_state_and_foreign_owner_after_native_join() {
    super::protected_response::native(ExecutionCase::CompletedNodeOffline).await;
}

pub(super) async fn node_offline(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
) {
    let cut = consumer.monotonic_deadline();
    super::completed::positive(consumer, context).await;
    super::worker_terminal::accepted(consumer, context.node).await;
    let report = consumer.source_completion_response_data().unwrap();
    let usage = consumer.source_completion_usage_data().unwrap();
    let original_answer = answer(consumer).unwrap();
    let original_state = context.node.state().await;
    assert_eq!(original_state, crate::NodeState::Schedulable);
    *context.node.state.write().await = crate::NodeState::Offline;
    let source = consumer.check_source_completion().await;
    let worker = consumer.check_worker_completion().await;
    let retained = consumer.source_completion_response_data() == Some(report)
        && consumer.source_completion_usage_data() == Some(usage)
        && answer(consumer) == Some(original_answer);
    let no_failure = consumer.source_completion_failure().is_none()
        && consumer.worker_completion_failure().is_none();
    // Restore before assertions so the original root never inherits the fault.
    *context.node.state.write().await = original_state;
    for result in [source, worker] {
        assert!(
            matches!(result, Err(MailboxHostError::NotSchedulable)),
            "Offline original must refuse current completion: {result:?}"
        );
    }
    assert!(retained && no_failure);
    consumer.check_source_completion().await.unwrap();
    consumer.check_worker_completion().await.unwrap();
    assert!(matches!(
        context
            .foreign
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert!(matches!(
        context
            .foreign
            .receive_mailbox_worker_completion(consumer)
            .await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert_eq!(consumer.source_completion_response_data(), Some(report));
    assert_eq!(consumer.source_completion_usage_data(), Some(usage));
    assert_eq!(answer(consumer), Some(original_answer));
    assert!(consumer.source_completion_failure().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    assert_eq!(consumer.monotonic_deadline(), cut);
    assert_eq!(context.node.state().await, crate::NodeState::Schedulable);
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(matches!(
        context
            .node
            .receive_mailbox_worker_completion(consumer)
            .await,
        Err(MailboxHostError::WorkerCompletionClaimed)
    ));
    println!("mailbox original joined current-Node witness: actual source0/worker0 and accepted original report/answer precede only original shared Node state Offline; both current completions NotSchedulable/history/no first failures unchanged, Schedulable restored before assertions and same original checks recover; actual foreign Node with matching labels refuses both completion factories ForeignOriginal before claim, original factories remain spent/same cut/no outcome rewrite; no signed-state/session/lease/new grant/work/hold/report/refund proof; actual root/native/key joins/full holds follow");
}
