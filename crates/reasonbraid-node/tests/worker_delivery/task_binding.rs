//! Original admission payload capture and borrowed task inspection, no child.
use super::*;
use reasonbraid_node::{
    prepare_guest_task, GuestTaskRun, HostBudgetLimits, PreparedHostTurn, MAX_TASK_COMMAND_BYTES,
};
use std::sync::Arc;

pub(super) async fn prepared(
    stub: &StubControlPlane,
    tag: &str,
    padded: Option<usize>,
) -> (
    Fixture,
    Node,
    Arc<LocalBudget>,
    PreparedHostTurn,
    reasonbraid_core::WorkItem,
    String,
) {
    prepared_with_lifetime(stub, tag, padded, std::time::Duration::from_secs(20)).await
}

pub(super) async fn prepared_with_lifetime(
    stub: &StubControlPlane,
    tag: &str,
    padded: Option<usize>,
    lifetime: std::time::Duration,
) -> (
    Fixture,
    Node,
    Arc<LocalBudget>,
    PreparedHostTurn,
    reasonbraid_core::WorkItem,
    String,
) {
    let limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(20),
            output_tokens: Some(20),
            wall_clock_seconds: Some(30),
        },
        64,
        64,
    )
    .unwrap();
    prepared_with_spec(
        stub,
        tag,
        padded,
        lifetime,
        TaskSpec {
            parent: host_calls::parent(),
            limits,
            objective: "keep this literal task; $(untrusted)".into(),
        },
    )
    .await
}

pub(super) struct TaskSpec {
    pub parent: BudgetDimensions,
    pub limits: HostBudgetLimits,
    pub objective: String,
}

pub(super) async fn prepared_with_spec(
    stub: &StubControlPlane,
    tag: &str,
    padded: Option<usize>,
    lifetime: std::time::Duration,
    spec: TaskSpec,
) -> (
    Fixture,
    Node,
    Arc<LocalBudget>,
    PreparedHostTurn,
    reasonbraid_core::WorkItem,
    String,
) {
    let limits = spec.limits;
    let (fixture, node, local, operation, work, raw) =
        seeded_with_spec(stub, tag, padded, spec).await;
    let now = UtcTimestamp::now();
    node.journal()
        .prepare_attempt("patt_task_binding", &operation, now)
        .await
        .unwrap();
    let owner = node
        .prepare_host_turn(
            "patt_task_binding",
            limits,
            now.checked_add_duration(lifetime).unwrap(),
            local.clone(),
        )
        .await
        .unwrap();
    (fixture, node, local, owner, work, raw)
}

// Seed the same actual command/Node/local data before any original host
// preparation. Fixed owning-flow controls must own admission themselves.
pub(super) async fn seeded_with_spec(
    stub: &StubControlPlane,
    tag: &str,
    padded: Option<usize>,
    spec: TaskSpec,
) -> (
    Fixture,
    Node,
    Arc<LocalBudget>,
    String,
    reasonbraid_core::WorkItem,
    String,
) {
    let TaskSpec {
        parent, objective, ..
    } = spec;
    let (fixture, node) = node_at(stub, tag).await;
    node.reconcile().await.unwrap();
    let command =
        seed_with_reservation(node.journal(), tag, serde_json::to_value(parent).unwrap()).await;
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let original: String = sqlx::query_scalar("SELECT payload FROM commands WHERE command_id=?")
        .bind(&command)
        .fetch_one(&db)
        .await
        .unwrap();
    let mut value: Value = serde_json::from_str(&original).unwrap();
    // Complete the existing public wire work before its original admission.
    value["agent_role"] = json!("role-one");
    value["subject"] = json!("original bounded task 雪");
    value["objective"] = json!(objective);
    value["reservation_reason"] = Value::Null;
    value["allow_possible_duplicate"] = json!(false);
    let work = serde_json::from_value(value.clone()).unwrap();
    let mut raw = value.to_string();
    if let Some(maximum) = padded {
        assert!(maximum >= raw.len());
        raw.extend(std::iter::repeat_n(' ', maximum - raw.len()));
    }
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(&raw)
        .bind(&command)
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
    let now = UtcTimestamp::now();
    let operation = node
        .journal()
        .ensure_operation(&command, now)
        .await
        .unwrap()
        .operation_id;
    let local = Arc::new(LocalBudget::new(parent));
    (fixture, node, local, operation, work, raw)
}

#[tokio::test]
async fn task_preparation_keeps_original_work_custody_and_refuses_fabricated_intent() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, mut original, work, _) = prepared(&stub, "task-bind", None).await;
    let scope = original.scope().clone();
    let parent = original.parent().clone();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    let request = GuestTaskRun::from_work(&work, scope.deadline)
        .unwrap()
        .request();
    for case in ["text", "deadline", "operation", "fixture"] {
        let mut changed = request.clone();
        match case {
            "text" => changed.payload["work"]["objective"] = json!("replacement goal"),
            "deadline" => {
                changed.deadline = Some(scope.deadline.checked_add_millis(1_000).unwrap())
            }
            "fixture" => {
                changed.payload = json!({"kind":"guest_fixture","profile":"darwin_arm64_serial_fixture","version":1})
            }
            _ => (),
        }
        let error = prepare_guest_task(
            original,
            &changed,
            if case == "operation" {
                "op_other"
            } else {
                operation
            },
        )
        .unwrap_err();
        let (error, returned) = error.into_parts();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert!(!error.to_string().contains("replacement goal"));
        assert_eq!(returned.scope().binding, scope.binding);
        assert_eq!(returned.parent(), &parent);
        original = returned;
    }
    let task = prepare_guest_task(original, &request, operation).unwrap();
    task.check_original().await.unwrap();
    assert!(task.run().matches_work_data(&work));
    assert_eq!(task.prepared_turn().scope().scope_id, scope.scope_id);
    assert!(!format!("{task:?}").contains(&work.objective));
    assert_eq!(
        node.journal()
            .attempt_summary(&scope.attempt_id)
            .await
            .unwrap()
            .status,
        "prepared"
    );
    assert!(node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(local.consumed().await, parent.dimensions);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn later_journal_edit_cannot_replace_original_task_or_authorize_current_inspection() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, original, work, raw) = prepared(&stub, "task-edit", None).await;
    let scope = original.scope().clone();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    let request = GuestTaskRun::from_work(&work, scope.deadline)
        .unwrap()
        .request();
    let task = prepare_guest_task(original, &request, operation).unwrap();
    task.check_original().await.unwrap();
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let mut changed = work.clone();
    changed.objective = "later replacement goal".into();
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(serde_json::to_string(&changed).unwrap())
        .bind(scope.binding["command_id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    let refused = task.check_original().await.unwrap_err();
    assert!(refused
        .to_string()
        .contains("original task command payload changed"));
    let (original, _) = task.into_parts();
    let replacement = GuestTaskRun::from_work(&changed, scope.deadline)
        .unwrap()
        .request();
    let (_, original) = prepare_guest_task(original, &replacement, operation)
        .unwrap_err()
        .into_parts();
    let task = prepare_guest_task(original, &request, operation).unwrap();
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(&raw)
        .bind(scope.binding["command_id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
    // Read-only inspection can repeat after repair; it starts no work.
    task.check_original().await.unwrap();
    node.journal()
        .set_revocation_epoch_for(TENANT, 8)
        .await
        .unwrap();
    assert!(task.check_original().await.is_err());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap()
        .is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn canceled_task_inspection_retains_same_owner_and_prepared_full_hold() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, original, work, _) = prepared(&stub, "task-cancel", None).await;
    let scope = original.scope().clone();
    let request = GuestTaskRun::from_work(&work, scope.deadline)
        .unwrap()
        .request();
    let task = prepare_guest_task(
        original,
        &request,
        scope.binding["operation_id"].as_str().unwrap(),
    )
    .unwrap();
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(30), task.check_original())
            .await
            .is_err()
    );
    assert_eq!(task.prepared_turn().scope().scope_id, scope.scope_id);
    writer.rollback().await.unwrap();
    db.close().await;
    task.check_original().await.unwrap();
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap()
        .is_empty());
    let (returned, run) = task.into_parts();
    assert_eq!(returned.scope().binding, scope.binding);
    assert_eq!(run.deadline(), scope.deadline);
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn bounded_original_payload_capture_does_not_restrict_generic_host_start() {
    for bytes in [MAX_TASK_COMMAND_BYTES, MAX_TASK_COMMAND_BYTES + 1] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node, local, original, work, _) =
            prepared(&stub, "task-extent", Some(bytes)).await;
        let scope = original.scope().clone();
        let request = GuestTaskRun::from_work(&work, scope.deadline)
            .unwrap()
            .request();
        let original = match prepare_guest_task(
            original,
            &request,
            scope.binding["operation_id"].as_str().unwrap(),
        ) {
            Ok(task) => {
                assert_eq!(bytes, MAX_TASK_COMMAND_BYTES);
                task.check_original().await.unwrap();
                task.into_parts().0
            }
            Err(error) => {
                assert_eq!(bytes, MAX_TASK_COMMAND_BYTES + 1);
                error.into_parts().1
            }
        };
        // This is the existing generic marker only, never a task/child grant.
        let active = original.begin().await.unwrap();
        assert_eq!(active.scope().scope_id, scope.scope_id);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert_eq!(
            node.journal()
                .attempt_summary(&scope.attempt_id)
                .await
                .unwrap()
                .status,
            "dispatched"
        );
        assert!(stub.events().is_empty());
    }
}
