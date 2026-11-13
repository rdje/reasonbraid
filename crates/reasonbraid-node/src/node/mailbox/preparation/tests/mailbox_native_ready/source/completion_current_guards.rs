//! Actual joined source/worker history remains DATA when current policy refuses.
use super::*;

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; current policy after actual source0/worker0"]
async fn original_mailbox_current_policy_refuses_after_source_and_worker_join() {
    super::protected_response::native(ExecutionCase::CompletedPolicyChanged).await;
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
