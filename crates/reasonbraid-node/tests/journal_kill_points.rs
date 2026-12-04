//! WP3 kill-point integration tests for the node journal (`PHASE-0.3.1`).
//!
//! `KICKOFF.md` WP3: "Inject termination before and after every journal transition."
//! These tests walk the `.3.1` journal seams and simulate a crash at each one by
//! dropping the journal handle without any checkpoint — what survives in the file is
//! exactly what a killed process would leave (each transition is its own committed
//! transaction; no external service is involved, so these run in plain `cargo test`).
//!
//! The acceptance: a crash **after a possible dispatch** recovers as `outcome_unknown`
//! unless the adapter can prove the result; a crash **before** the boundary is
//! `safe_to_redeliver`; and operators can see all of it without opening SQLite by hand
//! (that last leg is `tests/journal_cli.rs`).

use chrono::{DateTime, Utc};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_node::{CommandInput, Journal, ProvenStatus, ResultEvent};
use serde_json::{json, Value};

/// A unique journal path under the repo's build dir (same volume as the repo, per the
/// data-locality policy), with the root derived at RUNTIME rather than baked in
/// at compile time. ⛔ The superseded comment here read *`CARGO_TARGET_TMPDIR` is
/// provided to integration tests*; measured three ways, it is UNSET in this
/// project's runs, so the fallback it named as the exception was the only path
/// ever taken (`SIGNOFF-REPAIR.11.2.1.2.1`).
/// A fixture directory for one test, created exclusively on the repository's own
/// volume and REMOVED when the test passes (`SIGNOFF-REPAIR.11.2.1.3.2.2`). A
/// failing test keeps its fixture, and everything in it, as the diagnostic.
///
/// ⚠️ The guard must be BOUND to a local: as a temporary it would be dropped at
/// the end of its statement, taking the journal file with it. Every call site
/// below binds it and reads the journal as `fixture.join("node.db")`.
fn journal_fixture(name: &str) -> Fixture {
    Fixture::create("journal-tests", name).expect("the fixture directory is new")
}

fn now() -> DateTime<Utc> {
    Utc::now()
}

fn command<'a>(command_id: &'a str, cursor: &'a str, payload: &'a Value) -> CommandInput<'a> {
    CommandInput {
        command_id,
        tenant_id: "ten_00000000-0000-7000-8000-000000000000",
        thread_id: "thr_00000000-0000-7000-8000-000000000000",
        payload,
        authz_ref: None,
        policy_digest: None,
        decided_at: None,
        revocation_epoch: None,
        server_cursor: cursor,
    }
}

/// Seed command + operation and return `(operation_id, journal)`.
async fn seed_command(journal: &Journal, tag: &str) -> String {
    let cmd_id = format!("cmd_{tag}");
    let payload = json!({ "operation": "contribute" });
    journal
        .record_command(&command(&cmd_id, "c1", &payload), now().into())
        .await
        .expect("record command");
    let op = journal
        .ensure_operation(&cmd_id, now().into())
        .await
        .expect("ensure operation");
    assert!(op.created);
    op.operation_id
}

/// KP-1 — crash BEFORE the command is recorded: nothing was persisted; the node can
/// simply receive the command again.
#[tokio::test]
async fn kp1_crash_before_command_record_persists_nothing() {
    let fixture = journal_fixture("kp1");
    let path = fixture.join("node.db");
    {
        let _journal = Journal::open(&path).await.unwrap();
    } // crash before any write

    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(journal.counts().await.unwrap().commands, 0);
    assert!(journal
        .recover(now())
        .await
        .unwrap()
        .now_ambiguous
        .is_empty());
    // Redelivery after the crash records cleanly.
    let op = seed_command(&journal, "kp1-redeliver").await;
    assert!(!op.is_empty());
}

/// KP-2 — crash AFTER the command record, BEFORE the operation exists: the command is
/// durable; the node derives the operation (exactly once) after restart.
#[tokio::test]
async fn kp2_crash_between_command_and_operation() {
    let fixture = journal_fixture("kp2");
    let path = fixture.join("node.db");
    let (cmd_id, _) = {
        let journal = Journal::open(&path).await.unwrap();
        let cmd_id = "cmd_kp2".to_string();
        let payload = json!({ "operation": "contribute" });
        journal
            .record_command(&command(&cmd_id, "c1", &payload), now().into())
            .await
            .unwrap();
        (cmd_id, journal)
    }; // crash before ensure_operation

    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(journal.counts().await.unwrap().commands, 1);
    let op = journal
        .ensure_operation(&cmd_id, now().into())
        .await
        .unwrap();
    assert!(op.created);
    let replay = journal
        .ensure_operation(&cmd_id, now().into())
        .await
        .unwrap();
    assert!(
        !replay.created,
        "the restarted node must not double the operation"
    );
    assert_eq!(op.operation_id, replay.operation_id);
}

/// KP-3 — crash AFTER prepare, BEFORE the dispatch boundary record: recovery reports
/// `safe_to_redeliver`; the attempt stays `prepared` (the boundary was never crossed,
/// so redelivery cannot duplicate a provider effect).
#[tokio::test]
async fn kp3_crash_after_prepare_before_dispatch() {
    let fixture = journal_fixture("kp3");
    let path = fixture.join("node.db");
    let (attempt_id, _op) = {
        let journal = Journal::open(&path).await.unwrap();
        let op = seed_command(&journal, "kp3").await;
        let attempt_id = "patt_kp3".to_string();
        journal
            .prepare_attempt(&attempt_id, &op, now())
            .await
            .unwrap();
        (attempt_id, journal)
    }; // crash before record_dispatch

    let journal = Journal::open(&path).await.unwrap();
    let report = journal.recover(now()).await.unwrap();
    assert!(report.now_ambiguous.is_empty());
    assert_eq!(report.safe_to_redeliver.len(), 1);
    assert_eq!(report.safe_to_redeliver[0].attempt_id, attempt_id);
    assert_eq!(report.safe_to_redeliver[0].status, "prepared");
    // Redelivery resumes from the durable attempt: dispatch can still be recorded.
    journal
        .record_dispatch(&attempt_id, Some("prv_kp3"), now())
        .await
        .unwrap();
    assert_eq!(
        journal.pending_attempts().await.unwrap()[0].status,
        "dispatched"
    );
}

/// KP-4 — crash AFTER the dispatch boundary record, BEFORE the adapter runs. The
/// journal cannot know whether the provider was ever contacted, so recovery reports
/// `outcome_unknown` — the honest answer is ambiguity, not a silent retry.
#[tokio::test]
async fn kp4_crash_after_dispatch_before_adapter_call() {
    let fixture = journal_fixture("kp4");
    let path = fixture.join("node.db");
    let attempt_id = {
        let journal = Journal::open(&path).await.unwrap();
        let op = seed_command(&journal, "kp4").await;
        let attempt_id = "patt_kp4".to_string();
        journal
            .prepare_attempt(&attempt_id, &op, now())
            .await
            .unwrap();
        journal
            .record_dispatch(&attempt_id, Some("prv_kp4"), now())
            .await
            .unwrap();
        attempt_id
    }; // crash: the boundary record committed, the adapter never ran

    let journal = Journal::open(&path).await.unwrap();
    let report = journal.recover(now()).await.unwrap();
    assert_eq!(report.now_ambiguous.len(), 1);
    assert_eq!(report.now_ambiguous[0].attempt_id, attempt_id);
    assert_eq!(report.now_ambiguous[0].status, "outcome_unknown");
}

/// KP-5 — crash AFTER the adapter finished, BEFORE the result was recorded — followed
/// by the acceptance's escape hatch: the adapter CAN prove the result via status
/// lookup, so the attempt lands on `completed` instead of staying ambiguous.
#[tokio::test]
async fn kp5_crash_before_result_record_then_adapter_proves_it() {
    let fixture = journal_fixture("kp5");
    let path = fixture.join("node.db");
    let attempt_id = {
        let journal = Journal::open(&path).await.unwrap();
        let op = seed_command(&journal, "kp5").await;
        let attempt_id = "patt_kp5".to_string();
        journal
            .prepare_attempt(&attempt_id, &op, now())
            .await
            .unwrap();
        journal
            .record_dispatch(&attempt_id, Some("prv_kp5"), now())
            .await
            .unwrap();
        // The fake adapter "did the work" and knows it — but the result was never recorded.
        attempt_id
    }; // crash before record_completed

    let journal = Journal::open(&path).await.unwrap();
    let report = journal.recover(now()).await.unwrap();
    assert_eq!(
        report.now_ambiguous.len(),
        1,
        "no result recorded → ambiguous"
    );
    assert_eq!(
        report.now_ambiguous[0].provider_request_id.as_deref(),
        Some("prv_kp5")
    );

    // The adapter proves the result by provider status lookup (§11.3).
    journal
        .prove_result(
            &attempt_id,
            ProvenStatus::Completed,
            None,
            Some(&json!({ "provider_status_lookup": "completed" })),
            now(),
        )
        .await
        .unwrap();
    assert!(journal.ambiguous_attempts().await.unwrap().is_empty());
    assert_eq!(
        journal
            .attempt_history(&attempt_id)
            .await
            .unwrap()
            .last()
            .unwrap()
            .to_status,
        "completed"
    );
}

/// KP-6 — crash AFTER the result was recorded: the terminal state is untouched, and
/// no later recovery can re-open it.
#[tokio::test]
async fn kp6_crash_after_result_record_is_terminal() {
    let fixture = journal_fixture("kp6");
    let path = fixture.join("node.db");
    let attempt_id = {
        let journal = Journal::open(&path).await.unwrap();
        let op = seed_command(&journal, "kp6").await;
        let attempt_id = "patt_kp6".to_string();
        journal
            .prepare_attempt(&attempt_id, &op, now())
            .await
            .unwrap();
        journal
            .record_dispatch(&attempt_id, None, now())
            .await
            .unwrap();
        journal
            .record_completed(&attempt_id, Some(&json!({ "ok": true })), now())
            .await
            .unwrap();
        attempt_id
    }; // crash after the completed record

    let journal = Journal::open(&path).await.unwrap();
    let report = journal.recover(now()).await.unwrap();
    assert!(report.now_ambiguous.is_empty());
    assert!(report.safe_to_redeliver.is_empty());
    let counts = journal.counts().await.unwrap();
    assert_eq!(counts.attempts_completed, 1);
    assert_eq!(
        journal
            .attempt_history(&attempt_id)
            .await
            .unwrap()
            .last()
            .unwrap()
            .to_status,
        "completed"
    );
}

/// KP-6a — crash AFTER a completion journaled WITH its result event
/// (`SIGNOFF-REPAIR.4.4.4.1`): the restarted node finds the event pending under the
/// attempt's own operation, with its content, ready for the reconcile to re-emit
/// with its original id. Before the repair the completion and the event were two
/// transactions, and a crash between them left `completed` with no event: nothing
/// reported the result, the retry gate refused the item as terminal, and the paid
/// result was gone.
#[tokio::test]
async fn kp6a_crash_after_a_completion_with_its_result_leaves_the_result_pending() {
    let fixture = journal_fixture("kp6a");
    let path = fixture.join("node.db");
    let op = {
        let journal = Journal::open(&path).await.unwrap();
        let op = seed_command(&journal, "kp6a").await;
        journal
            .prepare_attempt("patt_kp6a", &op, now())
            .await
            .unwrap();
        journal
            .record_dispatch("patt_kp6a", None, now())
            .await
            .unwrap();
        journal
            .record_completed_with_event(
                "patt_kp6a",
                None,
                &ResultEvent {
                    event_id: "evt_kp6a".to_string(),
                    payload: json!({ "kind": "work_result", "content": "paid for" }),
                },
                now(),
            )
            .await
            .unwrap();
        op
    }; // crash immediately after the one transaction

    let journal = Journal::open(&path).await.unwrap();
    journal.recover(now()).await.unwrap();
    let pending = journal.pending_events().await.unwrap();
    assert_eq!(pending.len(), 1, "the result survived the crash, pending");
    assert_eq!(pending[0].event_id, "evt_kp6a", "under its original id");
    assert_eq!(
        pending[0].operation_id, op,
        "filed under the attempt's operation"
    );
    let payload: Value = serde_json::from_str(&pending[0].payload).unwrap();
    assert_eq!(payload["content"], "paid for");
    assert_eq!(journal.counts().await.unwrap().attempts_completed, 1);
}

/// The completion and its result event are ONE transaction, proven by making the
/// event's write fail (`SIGNOFF-REPAIR.4.4.4.1`): an event id already in the
/// journal refuses the insert, and the completion must roll back with it — the
/// attempt stays `dispatched`, with no transition row for a move that never
/// happened. Two transactions would leave it `completed` with no result, which is
/// exactly the loss this repair closes.
#[tokio::test]
async fn a_completion_whose_result_cannot_be_written_does_not_happen() {
    let fixture = journal_fixture("kp6a-atomic");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_command(&journal, "kp6a-atomic").await;
    journal
        .record_outgoing_event("evt_taken", &op, &json!({ "kind": "ready" }), now().into())
        .await
        .unwrap();
    journal
        .prepare_attempt("patt_atomic", &op, now())
        .await
        .unwrap();
    journal
        .record_dispatch("patt_atomic", None, now())
        .await
        .unwrap();
    let history_before = journal.attempt_history("patt_atomic").await.unwrap().len();

    let collided = journal
        .record_completed_with_event(
            "patt_atomic",
            None,
            &ResultEvent {
                event_id: "evt_taken".to_string(),
                payload: json!({ "kind": "work_result", "content": "lost?" }),
            },
            now(),
        )
        .await;
    assert!(collided.is_err(), "a colliding event id refuses the write");

    let history = journal.attempt_history("patt_atomic").await.unwrap();
    assert_eq!(
        history.last().unwrap().to_status,
        "dispatched",
        "the completion rolled back with its event"
    );
    assert_eq!(history.len(), history_before, "no transition row was kept");
    let pending = journal.pending_events().await.unwrap();
    assert_eq!(pending.len(), 1, "only the event that was already there");
    assert_eq!(pending[0].event_id, "evt_taken");
}

/// KP-7 — crash AFTER the ambiguity was already recorded: recovery is a no-op (the
/// attempt stays ambiguous exactly once, with one boundary ledger row per move).
#[tokio::test]
async fn kp7_crash_after_outcome_unknown_is_stable() {
    let fixture = journal_fixture("kp7");
    let path = fixture.join("node.db");
    let attempt_id = {
        let journal = Journal::open(&path).await.unwrap();
        let op = seed_command(&journal, "kp7").await;
        let attempt_id = "patt_kp7".to_string();
        journal
            .prepare_attempt(&attempt_id, &op, now())
            .await
            .unwrap();
        journal
            .record_dispatch(&attempt_id, None, now())
            .await
            .unwrap();
        journal
            .record_outcome_unknown(&attempt_id, Some("adapter timeout"), now())
            .await
            .unwrap();
        attempt_id
    }; // crash after the ambiguity record

    let journal = Journal::open(&path).await.unwrap();
    let report = journal.recover(now()).await.unwrap();
    assert_eq!(report.now_ambiguous.len(), 1);
    assert_eq!(report.now_ambiguous[0].attempt_id, attempt_id);
    assert_eq!(journal.attempt_history(&attempt_id).await.unwrap().len(), 2);
}

/// KP-8 — crash AFTER the event was emitted, BEFORE the acknowledgement: the event
/// shows in the pending view and can be acknowledged by the restarted node (the
/// server cursor travels with the ack — reconnect evidence for `.3.2`).
#[tokio::test]
async fn kp8_crash_between_event_emission_and_ack() {
    let fixture = journal_fixture("kp8");
    let path = fixture.join("node.db");
    let (event_id, _op) = {
        let journal = Journal::open(&path).await.unwrap();
        let op = seed_command(&journal, "kp8").await;
        let event_id = "evt_kp8".to_string();
        journal
            .record_outgoing_event(
                &event_id,
                &op,
                &json!({ "event_type": "ready" }),
                now().into(),
            )
            .await
            .unwrap();
        (event_id, journal)
    }; // crash before the server acknowledgement

    let journal = Journal::open(&path).await.unwrap();
    let pending = journal.pending_events().await.unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].event_id, event_id);

    // The restarted node re-sends the pending event and records the ack + cursor.
    assert!(journal
        .acknowledge_event(&event_id, "c42", now().into())
        .await
        .unwrap());
    assert!(journal.pending_events().await.unwrap().is_empty());
    let counts = journal.counts().await.unwrap();
    assert_eq!(counts.events_emitted, 1);
    assert_eq!(counts.events_acked, 1);
}

/// KP-9 — crash AFTER the acknowledgement: the ack survives; the event never returns
/// to the pending view.
#[tokio::test]
async fn kp9_crash_after_ack_is_terminal() {
    let fixture = journal_fixture("kp9");
    let path = fixture.join("node.db");
    let event_id = {
        let journal = Journal::open(&path).await.unwrap();
        let op = seed_command(&journal, "kp9").await;
        let event_id = "evt_kp9".to_string();
        journal
            .record_outgoing_event(
                &event_id,
                &op,
                &json!({ "event_type": "ready" }),
                now().into(),
            )
            .await
            .unwrap();
        assert!(journal
            .acknowledge_event(&event_id, "c9", now().into())
            .await
            .unwrap());
        event_id
    }; // crash after the ack

    let journal = Journal::open(&path).await.unwrap();
    assert!(journal.pending_events().await.unwrap().is_empty());
    assert!(
        !journal
            .acknowledge_event(&event_id, "c9", now().into())
            .await
            .unwrap(),
        "redelivered ack is idempotent, not a new acknowledgement"
    );
}

/// The whole WP3 acceptance in one end-to-end replay: crash mid-attempt → ambiguous →
/// operator sees it via the journal API → adapter proves → terminal. At no point is
/// the attempt silently retried.
#[tokio::test]
async fn end_to_end_crash_recovery_never_silently_retries() {
    let fixture = journal_fixture("e2e");
    let path = fixture.join("node.db");
    let attempt_id = {
        let journal = Journal::open(&path).await.unwrap();
        let op = seed_command(&journal, "e2e").await;
        let attempt_id = "patt_e2e".to_string();
        journal
            .prepare_attempt(&attempt_id, &op, now())
            .await
            .unwrap();
        journal
            .record_dispatch(&attempt_id, Some("prv_e2e"), now())
            .await
            .unwrap();
        attempt_id
    }; // crash after possible dispatch

    let journal = Journal::open(&path).await.unwrap();
    let ambiguous = journal.ambiguous_attempts().await.unwrap();
    assert!(
        ambiguous.is_empty(),
        "before recovery the state is `dispatched`, not yet ambiguous"
    );

    let report = journal.recover(now()).await.unwrap();
    assert_eq!(report.now_ambiguous.len(), 1);
    assert_eq!(report.now_ambiguous[0].attempt_id, attempt_id);

    // The node supervisor does NOT retry: the ambiguous view is what reconciliation
    // and the operator see. The adapter's status lookup proves success instead.
    journal
        .prove_result(
            &attempt_id,
            ProvenStatus::Completed,
            None,
            Some(&json!({ "provider_status_lookup": "completed" })),
            now(),
        )
        .await
        .unwrap();
    let counts = journal.counts().await.unwrap();
    assert_eq!(counts.attempts_completed, 1);
    assert_eq!(counts.attempts_outcome_unknown, 0);
}
