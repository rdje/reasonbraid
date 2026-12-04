use super::*;
use crate::journal::Journal;
use chrono::{DateTime, Utc};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::UtcTimestamp;
use serde_json::json;
use sqlx::sqlite::SqliteConnectOptions;

const DECIDED: &str = "2026-11-05T22:26:09.191673+00:00";

fn at() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(DECIDED)
        .unwrap()
        .with_timezone(&Utc)
}

fn command<'a>(cursor: &'a str, payload: &'a Value) -> CommandInput<'a> {
    CommandInput {
        command_id: "cmd_retry",
        tenant_id: "ten_retry",
        thread_id: "thr_retry",
        payload,
        authz_ref: Some("admission"),
        policy_digest: Some("policy"),
        decided_at: Some(DECIDED),
        revocation_epoch: Some(1),
        server_cursor: cursor,
    }
}

async fn setup(name: &str) -> (Fixture, Journal, String) {
    let fixture = Fixture::create("retry-admission", name).unwrap();
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    journal
        .record_command(&command("1", &json!({"kind":"work"})), at().into())
        .await
        .unwrap();
    let operation = journal
        .ensure_operation("cmd_retry", at().into())
        .await
        .unwrap();
    (fixture, journal, operation.operation_id)
}

async fn refusal(journal: &Journal, operation: &str, id: &str) {
    journal
        .prepare_attempt(id, operation, at().into())
        .await
        .unwrap();
    journal
        .record_failed_before_dispatch(id, Some("owned refusal"), at().into())
        .await
        .unwrap();
}

async fn count(journal: &Journal, operation: &str) -> usize {
    journal
        .retry_context("cmd_retry", Some(operation))
        .await
        .unwrap()
        .1
}

async fn observations(journal: &Journal) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM retry_admission_observations")
        .fetch_one(&journal.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn new_cursor_retires_only_completed_refusals_without_rewriting_history() {
    let (fixture, journal, operation) = setup("durable").await;
    refusal(&journal, &operation, "refused").await;
    journal
        .prepare_attempt("prepared", &operation, at().into())
        .await
        .unwrap();
    journal
        .prepare_attempt("unknown", &operation, at().into())
        .await
        .unwrap();
    journal
        .record_dispatch("unknown", None, at().into())
        .await
        .unwrap();
    journal.recover(at().into()).await.unwrap();
    journal
        .prepare_attempt("completed", &operation, at().into())
        .await
        .unwrap();
    journal
        .record_dispatch("completed", None, at().into())
        .await
        .unwrap();
    journal
        .record_completed("completed", None, at().into())
        .await
        .unwrap();
    assert_eq!(count(&journal, &operation).await, 4);
    let history = journal.attempt_history("refused").await.unwrap();
    let before: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT attempt_id,status,created_at,updated_at FROM attempts ORDER BY attempt_id",
    )
    .fetch_all(&journal.pool)
    .await
    .unwrap();
    // Administrative replay has a new ordered cursor even when decision dates
    // happen to be equal. Its transaction, not a date comparison, renews work.
    journal
        .record_command(
            &command("2", &json!({"kind":"different-work"})),
            at().into(),
        )
        .await
        .unwrap();
    assert_eq!(count(&journal, &operation).await, 3);
    assert_eq!(
        journal.attempt_history("refused").await.unwrap().len(),
        history.len()
    );
    let after: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT attempt_id,status,created_at,updated_at FROM attempts ORDER BY attempt_id",
    )
    .fetch_all(&journal.pool)
    .await
    .unwrap();
    assert_eq!(before, after);
    let payload: String = sqlx::query_scalar("SELECT payload FROM commands")
        .fetch_one(&journal.pool)
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&payload).unwrap()["kind"],
        "work"
    );
    let options = SqliteConnectOptions::new()
        .filename(fixture.join("node.db"))
        .read_only(true);
    let reader = sqlx::SqlitePool::connect_with(options).await.unwrap();
    let visible: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM retry_refusal_retirements")
        .fetch_one(&reader)
        .await
        .unwrap();
    assert_eq!(visible, 1);
    reader.close().await;
    journal.pool.close().await;
    let reopened = Journal::open(fixture.join("node.db")).await.unwrap();
    assert_eq!(count(&reopened, &operation).await, 3);
    assert_eq!(reopened.health().await.unwrap().user_version, 20);
}

#[tokio::test]
async fn duplicate_stale_conflicting_and_incomplete_deliveries_grant_no_credit() {
    let (_fixture, journal, operation) = setup("ordering").await;
    refusal(&journal, &operation, "old").await;
    journal
        .record_command(&command("2", &json!({})), at().into())
        .await
        .unwrap();
    refusal(&journal, &operation, "new").await;
    journal
        .record_command(&command("2", &json!({})), at().into())
        .await
        .unwrap();
    let payload = json!({"reservation":{"id":"new"}, "kind":"work"});
    let mut stale = command("1", &payload);
    stale.policy_digest = Some("stale");
    journal.record_command(&stale, at().into()).await.unwrap();
    assert_eq!(
        journal
            .cached_decision("cmd_retry")
            .await
            .unwrap()
            .unwrap()
            .policy_digest,
        "policy"
    );
    let mut conflict = command("2", &payload);
    conflict.authz_ref = Some("conflict");
    assert!(journal
        .record_command(&conflict, at().into())
        .await
        .is_err());
    let mut wrong_binding = command("3", &payload);
    wrong_binding.tenant_id = "ten_other";
    assert!(journal
        .record_command(&wrong_binding, at().into())
        .await
        .is_err());
    assert_eq!(observations(&journal).await, 2);
    assert_eq!(count(&journal, &operation).await, 1);
    let mut partial = command("3", &payload);
    partial.policy_digest = None;
    journal.record_command(&partial, at().into()).await.unwrap();
    assert!(journal
        .retry_context("cmd_retry", Some(&operation))
        .await
        .unwrap()
        .0
        .is_none());
    assert_eq!(count(&journal, &operation).await, 1);
    // The only retirement remains the one causally preceding "new".
    let retired: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM retry_refusal_retirements")
        .fetch_one(&journal.pool)
        .await
        .unwrap();
    assert_eq!(retired, 1);
}

#[tokio::test]
async fn replay_compares_equivalent_instants_without_rewriting_history() {
    let (_fixture, journal, operation) = setup("equivalent-instants").await;
    refusal(&journal, &operation, "original").await;
    let payload = json!({"kind":"work"});
    let mut redelivery = command("1", &payload);
    redelivery.decided_at = Some("2026-11-05T17:26:09.191673-05:00");
    assert!(
        journal
            .record_command(&redelivery, at().into())
            .await
            .unwrap()
            .already_known
    );

    let mut conflict = redelivery;
    conflict.decided_at = Some("2026-11-05T17:26:09.191673001-05:00");
    assert!(matches!(
        journal.record_command(&conflict, at().into()).await,
        Err(JournalError::CorruptState {
            key: "retry admission observation",
            ..
        })
    ));

    let saved: String = sqlx::query_scalar(
        "SELECT decided_at FROM retry_admission_observations WHERE command_id = 'cmd_retry'",
    )
    .fetch_one(&journal.pool)
    .await
    .unwrap();
    assert_eq!(saved, DECIDED);
    assert_eq!(observations(&journal).await, 1);
    assert_eq!(count(&journal, &operation).await, 1);
    assert_eq!(
        journal
            .cached_decision("cmd_retry")
            .await
            .unwrap()
            .unwrap()
            .decided_at,
        UtcTimestamp::from(at())
    );
}

#[tokio::test]
async fn legacy_floor_covers_ack_and_server_history_without_initial_credit() {
    let fixture = Fixture::create("retry-admission", "legacy").unwrap();
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    // Exactly the columns an old binary writes: no fabricated modern receipt.
    sqlx::query("INSERT INTO commands(command_id,tenant_id,thread_id,payload,authz_ref,policy_digest,decided_at,revocation_epoch,server_cursor,received_at) VALUES('cmd_retry','ten_retry','thr_retry','{}','admission','policy',?,1,'1',?)")
        .bind(DECIDED).bind(DECIDED).execute(&journal.pool).await.unwrap();
    let operation = journal
        .ensure_operation("cmd_retry", at().into())
        .await
        .unwrap()
        .operation_id;
    refusal(&journal, &operation, "legacy").await;
    journal.set_last_acked_cursor(3).await.unwrap();
    let floor_at = at() + chrono::TimeDelta::nanoseconds(451);
    assert_eq!(
        journal
            .establish_legacy_retry_floor(2, floor_at.into())
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        journal
            .establish_legacy_retry_floor(9, at().into())
            .await
            .unwrap(),
        0
    );
    let recorded_at: String = sqlx::query_scalar(
        "SELECT recorded_at FROM retry_admission_observations WHERE kind='legacy_floor'",
    )
    .fetch_one(&journal.pool)
    .await
    .unwrap();
    assert_eq!(recorded_at, floor_at.to_rfc3339());
    journal
        .record_command(&command("3", &json!({})), at().into())
        .await
        .unwrap();
    assert_eq!(count(&journal, &operation).await, 1);
    journal
        .record_command(&command("4", &json!({})), at().into())
        .await
        .unwrap();
    assert_eq!(count(&journal, &operation).await, 0);
    let floor: (i64, i64, i64) = sqlx::query_as("SELECT cursor_floor,server_high_water,durable_ack_floor FROM retry_admission_observations WHERE kind='legacy_floor'")
        .fetch_one(&journal.pool).await.unwrap();
    assert_eq!(floor, (3, 2, 3));
}

#[tokio::test]
async fn identical_old_writer_updates_require_a_new_generation_floor() {
    let (_fixture, journal, operation) = setup("old-writer").await;
    refusal(&journal, &operation, "old").await;
    journal
        .record_command(&command("2", &json!({})), at().into())
        .await
        .unwrap();
    assert_eq!(count(&journal, &operation).await, 0);
    // Old record_command can perform a cache update with byte-identical values.
    sqlx::query("UPDATE commands SET decided_at=decided_at WHERE command_id='cmd_retry'")
        .execute(&journal.pool)
        .await
        .unwrap();
    assert_eq!(count(&journal, &operation).await, 1);
    refusal(&journal, &operation, "unknown-era").await;
    journal
        .record_command(&command("3", &json!({})), at().into())
        .await
        .unwrap();
    assert_eq!(
        count(&journal, &operation).await,
        1,
        "no unobserved refusal was retired"
    );
    assert_eq!(
        journal
            .establish_legacy_retry_floor(3, at().into())
            .await
            .unwrap(),
        1
    );
    journal
        .record_command(&command("3", &json!({})), at().into())
        .await
        .unwrap();
    assert_eq!(count(&journal, &operation).await, 1);
    journal
        .record_command(&command("4", &json!({})), at().into())
        .await
        .unwrap();
    assert_eq!(count(&journal, &operation).await, 0);
    // A later rollback write needs a distinct floor, not the previous generation.
    sqlx::query("UPDATE commands SET payload=payload WHERE command_id='cmd_retry'")
        .execute(&journal.pool)
        .await
        .unwrap();
    assert_eq!(
        journal
            .establish_legacy_retry_floor(4, at().into())
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        journal
            .establish_legacy_retry_floor(4, at().into())
            .await
            .unwrap(),
        0
    );
    assert_eq!(count(&journal, &operation).await, 2);
}

#[tokio::test]
async fn retirement_fault_rolls_back_cache_and_observation_and_audit_is_immutable() {
    let (_fixture, journal, operation) = setup("atomic").await;
    refusal(&journal, &operation, "refused").await;
    sqlx::query("CREATE TRIGGER owned_retirement_fault BEFORE INSERT ON retry_refusal_retirements BEGIN SELECT RAISE(ABORT,'owned fault'); END")
        .execute(&journal.pool).await.unwrap();
    let payload = json!({});
    let mut incoming = command("2", &payload);
    incoming.policy_digest = Some("new");
    assert!(journal
        .record_command(&incoming, at().into())
        .await
        .is_err());
    assert_eq!(observations(&journal).await, 1);
    assert_eq!(
        journal
            .cached_decision("cmd_retry")
            .await
            .unwrap()
            .unwrap()
            .policy_digest,
        "policy"
    );
    assert_eq!(count(&journal, &operation).await, 1);
    sqlx::query("DROP TRIGGER owned_retirement_fault")
        .execute(&journal.pool)
        .await
        .unwrap();
    journal
        .record_command(&incoming, at().into())
        .await
        .unwrap();
    assert_eq!(count(&journal, &operation).await, 0);
    for statement in [
        "UPDATE retry_admission_observations SET kind=kind",
        "DELETE FROM retry_admission_observations",
        "UPDATE retry_refusal_retirements SET recorded_at=recorded_at",
        "DELETE FROM retry_refusal_retirements",
    ] {
        assert!(
            sqlx::query(statement).execute(&journal.pool).await.is_err(),
            "{statement}"
        );
    }
}

#[tokio::test]
async fn invalid_active_cursor_and_foreign_operation_refuse() {
    let (_fixture, journal, operation) = setup("invalid").await;
    assert!(journal
        .record_command(&command("opaque", &json!({})), at().into())
        .await
        .is_err());
    assert!(journal
        .record_command(&command("-1", &json!({})), at().into())
        .await
        .is_err());
    assert_eq!(observations(&journal).await, 1);
    assert!(journal
        .retry_context("other-command", Some(&operation))
        .await
        .is_err());
    assert!(journal
        .establish_legacy_retry_floor(-1, at().into())
        .await
        .is_err());
    assert!(journal
        .retry_context("absent", None)
        .await
        .unwrap()
        .0
        .is_none());
}
