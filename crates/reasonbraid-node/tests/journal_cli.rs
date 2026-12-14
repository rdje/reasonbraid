//! Integration tests for the `rb-journal` inspection CLI (`PHASE-0.3.1`).
//!
//! The WP3 acceptance: "operators can inspect pending and ambiguous journal entries
//! without opening SQLite manually." These tests run the real binary against journals
//! seeded through the library, and prove the CLI is read-only in practice: the file
//! bytes are unchanged by any inspection, and the CLI runs beside a live writer (WAL).

use std::path::PathBuf;
use std::process::Command;

use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{CommandInput, Journal, ProvenStatus};
use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_rb-journal");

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

fn now() -> UtcTimestamp {
    UtcTimestamp::now()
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

async fn seed_operation(journal: &Journal, tag: &str) -> String {
    let cmd_id = format!("cmd_{tag}");
    let payload = json!({ "operation": "contribute" });
    journal
        .record_command(&command(&cmd_id, "c1", &payload), now())
        .await
        .expect("record command");
    journal
        .ensure_operation(&cmd_id, now())
        .await
        .expect("ensure operation")
        .operation_id
}

/// A journal with one pending attempt (dispatched), one ambiguous attempt
/// (outcome_unknown with boundary history), and one emitted-but-unacked event.
async fn seed_rich_journal(path: &PathBuf) {
    let journal = Journal::open(path).await.unwrap();

    let op_a = seed_operation(&journal, "pending").await;
    journal
        .prepare_attempt("patt_pending", &op_a, now())
        .await
        .unwrap();
    journal
        .record_dispatch("patt_pending", Some("prv_pending"), now())
        .await
        .unwrap();

    let op_b = seed_operation(&journal, "ambiguous").await;
    journal
        .prepare_attempt("patt_ambiguous", &op_b, now())
        .await
        .unwrap();
    journal
        .record_dispatch("patt_ambiguous", Some("prv_ambiguous"), now())
        .await
        .unwrap();
    journal
        .record_outcome_unknown("patt_ambiguous", Some("adapter timeout"), now())
        .await
        .unwrap();

    journal
        .record_outgoing_event(
            "evt_pending",
            &op_a,
            &json!({ "event_type": "contribution.ready" }),
            now(),
        )
        .await
        .unwrap();
}

/// `inspect` reports the recorded durability profile, integrity, and row counts —
/// the operator sees the journal's real settings without touching SQLite.
#[tokio::test]
async fn inspect_reports_profile_and_counts() {
    let fixture = journal_fixture("cli-inspect");
    let path = fixture.join("node.db");
    seed_rich_journal(&path).await;

    let out = Command::new(BIN)
        .arg("inspect")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("journal_mode: wal (recorded profile)"),
        "{stdout}"
    );
    assert!(
        stdout.contains("synchronous: FULL (recorded profile)"),
        "{stdout}"
    );
    assert!(stdout.contains("quick_check: ok"), "{stdout}");
    assert!(
        stdout.lines().any(|line| line == "schema user_version: 20"),
        "{stdout}"
    );
    assert!(
        stdout.contains("attempts: prepared=0 dispatched=1"),
        "{stdout}"
    );
    assert!(stdout.contains("outcome_unknown=1"), "{stdout}");
    assert!(
        stdout.contains("outgoing events: emitted=1 acked=0"),
        "{stdout}"
    );

    let out = Command::new(BIN)
        .arg("inspect")
        .arg(&path)
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        report,
        json!({
            "journal": path.to_string_lossy(),
            "health": {
                "journal_mode": "wal",
                "synchronous": "FULL",
                "foreign_keys": 1,
                "busy_timeout_ms": 5000,
                "user_version": 20,
                "quick_check": "ok",
            },
            "counts": {
                "commands": 2,
                "operations": 2,
                "attempts_prepared": 0,
                "attempts_dispatched": 1,
                "attempts_completed": 0,
                "attempts_failed_before_dispatch": 0,
                "attempts_failed_known": 0,
                "attempts_outcome_unknown": 1,
                "attempts_reconciled": 0,
                "events_emitted": 1,
                "events_acked": 0,
            },
        })
    );
}

/// `pending` lists in-flight attempts and unacked events; `--json` is machine-readable
/// and carries the same facts.
#[tokio::test]
async fn pending_lists_inflight_attempts_and_unacked_events() {
    let fixture = journal_fixture("cli-pending");
    let path = fixture.join("node.db");
    seed_rich_journal(&path).await;

    let out = Command::new(BIN)
        .args(["pending", "--json"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap();

    let attempts = parsed["attempts"].as_array().unwrap();
    assert_eq!(
        attempts.len(),
        1,
        "only the dispatched attempt is pending: {parsed}"
    );
    assert_eq!(attempts[0]["attempt_id"], "patt_pending");
    assert_eq!(attempts[0]["status"], "dispatched");
    assert_eq!(attempts[0]["provider_request_id"], "prv_pending");

    let events = parsed["events"].as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["event_id"], "evt_pending");
}

#[tokio::test]
async fn events_selects_the_exact_original_even_after_acknowledgement() {
    let fixture = journal_fixture("cli-event-by-id");
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let operation = seed_operation(&journal, "event_lookup").await;
    let original = json!({"event_type": "contribution.ready", "detail": "original body"});
    journal
        .record_outgoing_event("evt_original", &operation, &original, now())
        .await
        .unwrap();
    journal
        .record_outgoing_event("evt_other", &operation, &json!({"other": true}), now())
        .await
        .unwrap();
    assert!(journal
        .acknowledge_event("evt_original", "c2", now())
        .await
        .unwrap());
    drop(journal);

    let before = std::fs::read(&path).unwrap();
    let run = |options: &[&str]| {
        Command::new(BIN)
            .arg("events")
            .arg(&path)
            .args(options)
            .output()
            .unwrap()
    };

    let out = run(&["--json"]);
    assert!(out.status.success());
    let all: Value = serde_json::from_slice(&out.stdout).unwrap();
    let all = all["events"].as_array().unwrap();
    assert_eq!(all.len(), 2);
    let expected = all
        .iter()
        .find(|event| event["event_id"] == "evt_original")
        .unwrap();
    assert_eq!(expected["payload"], original.to_string());

    let out = run(&["--event-id", "evt_original", "--json"]);
    assert!(out.status.success());
    let selected: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(selected, json!({"events": [expected]}));

    let out = run(&["--event-id", "evt_missing", "--json"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("event `evt_missing` not found"));
    assert_eq!(before, std::fs::read(&path).unwrap());
}

/// `ambiguous` lists outcome_unknown attempts with their before/after boundary
/// history — the evidence an operator needs to adjudicate or trigger a status lookup.
#[tokio::test]
async fn ambiguous_lists_with_boundary_history() {
    let fixture = journal_fixture("cli-ambiguous");
    let path = fixture.join("node.db");
    seed_rich_journal(&path).await;

    let out = Command::new(BIN)
        .args(["ambiguous", "--json"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap();

    let attempts = parsed["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["attempt"]["attempt_id"], "patt_ambiguous");
    assert_eq!(attempts[0]["attempt"]["status"], "outcome_unknown");
    assert_eq!(
        attempts[0]["attempt"]["provider_request_id"],
        "prv_ambiguous"
    );

    let transitions = attempts[0]["transitions"].as_array().unwrap();
    assert_eq!(transitions.len(), 2);
    assert_eq!(transitions[0]["from_status"], "prepared");
    assert_eq!(transitions[0]["to_status"], "dispatched");
    assert_eq!(transitions[1]["from_status"], "dispatched");
    assert_eq!(transitions[1]["to_status"], "outcome_unknown");
}

#[tokio::test]
async fn exact_attempt_reads_terminal_evidence_and_history_without_writing() {
    let fixture = journal_fixture("cli-exact-attempt");
    let path = fixture.join("node.db");
    seed_rich_journal(&path).await;
    let proof = json!({"reason": "provider audit shows no request"});
    let journal = Journal::open(&path).await.unwrap();
    journal
        .prove_result(
            "patt_ambiguous",
            ProvenStatus::FailedKnown,
            None,
            Some(&proof),
            now(),
        )
        .await
        .unwrap();
    drop(journal);

    let before = std::fs::read(&path).unwrap();
    let run = |cmd, options: &[&str]| {
        Command::new(BIN)
            .arg(cmd)
            .arg(&path)
            .args(options)
            .output()
            .unwrap()
    };

    let out = run("attempt", &["--attempt-id", "patt_ambiguous", "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["attempt"]["attempt_id"], "patt_ambiguous");
    assert_eq!(report["attempt"]["status"], "failed_known");
    assert_eq!(report["attempt"]["provider_request_id"], "prv_ambiguous");
    assert_eq!(
        serde_json::from_str::<Value>(report["attempt"]["evidence"].as_str().unwrap()).unwrap(),
        proof
    );
    let transitions = report["transitions"].as_array().unwrap();
    assert_eq!(transitions.len(), 3);
    assert_eq!(transitions[0]["from_status"], "prepared");
    assert_eq!(transitions[2]["from_status"], "outcome_unknown");
    assert_eq!(transitions[2]["to_status"], "failed_known");

    let out = run("attempt", &["--attempt-id", "patt_ambiguous"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("patt_ambiguous  failed_known"));
    assert!(text.contains("outcome_unknown -> failed_known"));

    let out = run("ambiguous", &["--json"]);
    assert!(out.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        json!({"attempts": []})
    );

    let out = run("attempt", &["--attempt-id", "patt_missing", "--json"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("attempt `patt_missing` not found"));
    assert_eq!(before, std::fs::read(&path).unwrap());
}

#[tokio::test]
async fn exact_command_preserves_the_original_receipt_and_reports_the_local_operation() {
    let fixture = journal_fixture("cli-exact-command");
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let payload = json!({"operation": "contribute"});
    let first_at = UtcTimestamp::from_unix_parts(1_800_000_000, 123_456_789).unwrap();
    let first = command("cmd_original", "c7", &payload);
    journal.record_command(&first, first_at).await.unwrap();

    let run = |options: &[&str]| {
        Command::new(BIN)
            .arg("command")
            .arg(&path)
            .args(options)
            .output()
            .unwrap()
    };
    let out = run(&["--command-id", "cmd_original", "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut expected = json!({
        "command_id": "cmd_original", "tenant_id": first.tenant_id, "thread_id": first.thread_id,
        "server_cursor": "c7", "received_at": first_at.to_rfc3339(), "operation_id": null,
    });
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        expected
    );

    let later = first_at.checked_add_millis(1000).unwrap();
    let duplicate = command("cmd_original", "c9", &payload);
    assert!(
        journal
            .record_command(&duplicate, later)
            .await
            .unwrap()
            .already_known
    );
    let operation = journal
        .ensure_operation("cmd_original", later)
        .await
        .unwrap();
    drop(journal);

    let before = std::fs::read(&path).unwrap();
    expected["operation_id"] = json!(operation.operation_id);
    let out = run(&["--command-id", "cmd_original", "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        expected
    );

    let out = run(&["--command-id", "cmd_original"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("server_cursor: c7"));
    assert!(text.contains(&format!("operation: {}", operation.operation_id)));

    let out = run(&["--command-id", "cmd_missing", "--json"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("command `cmd_missing` not found"));
    assert_eq!(before, std::fs::read(&path).unwrap());
}

#[tokio::test]
async fn exact_operation_links_the_command_to_its_attempts_without_writing() {
    let fixture = journal_fixture("cli-exact-operation");
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let operation = seed_operation(&journal, "tracked").await;
    let empty_operation = seed_operation(&journal, "unstarted").await;
    let first_at = UtcTimestamp::from_unix_parts(1_800_000_000, 123_456_789).unwrap();
    let second_at = first_at.checked_add_millis(1000).unwrap();
    journal
        .prepare_attempt("patt_first", &operation, first_at)
        .await
        .unwrap();
    journal
        .record_failed_before_dispatch("patt_first", Some("preflight refused"), first_at)
        .await
        .unwrap();
    journal
        .prepare_attempt("patt_second", &operation, second_at)
        .await
        .unwrap();
    drop(journal);

    let before = std::fs::read(&path).unwrap();
    let run = |cmd, options: &[&str]| {
        Command::new(BIN)
            .arg(cmd)
            .arg(&path)
            .args(options)
            .output()
            .unwrap()
    };
    let json = |cmd, options: &[&str]| {
        let out = run(cmd, options);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };

    let receipt = json("command", &["--command-id", "cmd_tracked", "--json"]);
    let operation_id = receipt["operation_id"].as_str().unwrap();
    let report = json("operation", &["--operation-id", operation_id, "--json"]);
    assert_eq!(report["operation_id"], operation_id);
    assert_eq!(report["command_id"], "cmd_tracked");
    let attempts = report["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0]["attempt_id"], "patt_first");
    assert_eq!(attempts[0]["status"], "failed_before_dispatch");
    assert_eq!(attempts[1]["attempt_id"], "patt_second");
    assert_eq!(attempts[1]["status"], "prepared");

    let attempt_id = attempts[0]["attempt_id"].as_str().unwrap();
    let attempt = json("attempt", &["--attempt-id", attempt_id, "--json"]);
    assert_eq!(attempt["attempt"], attempts[0]);
    assert_eq!(
        attempt["transitions"][0]["to_status"],
        "failed_before_dispatch"
    );

    let empty = json("operation", &["--operation-id", &empty_operation, "--json"]);
    assert_eq!(empty["command_id"], "cmd_unstarted");
    assert_eq!(empty["attempts"], json!([]));

    let out = run("operation", &["--operation-id", operation_id]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("patt_first  failed_before_dispatch"));

    let out = run("operation", &["--operation-id", "op_missing", "--json"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("operation `op_missing` not found"));
    assert_eq!(before, std::fs::read(&path).unwrap());
}

/// The CLI is read-only in practice: every inspection leaves the journal file
/// byte-identical (the handle is `SQLITE_OPEN_READONLY`), so operators can never
/// damage the journal by looking at it.
#[tokio::test]
async fn inspections_never_mutate_the_journal_file() {
    let fixture = journal_fixture("cli-readonly");
    let path = fixture.join("node.db");
    seed_rich_journal(&path).await;

    let before = std::fs::read(&path).unwrap();
    let runs: [&[&str]; 6] = [
        &["inspect"],
        &["inspect", "--json"],
        &["pending"],
        &["pending", "--json"],
        &["ambiguous"],
        &["ambiguous", "--json"],
    ];
    for args in runs {
        let out = Command::new(BIN).args(args).arg(&path).output().unwrap();
        assert!(
            out.status.success(),
            "{args:?} stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let after = std::fs::read(&path).unwrap();
    assert_eq!(before, after, "inspection must not mutate the journal file");
}

/// The CLI runs BESIDE a live node (the writer holds the journal open): WAL mode
/// gives the reader the committed state without disturbing the writer.
#[tokio::test]
async fn cli_runs_beside_a_live_writer() {
    let fixture = journal_fixture("cli-live");
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    seed_rich_journal(&path).await;
    // journal (the "node") stays open for the whole CLI run below.

    let out = Command::new(BIN)
        .arg("inspect")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("quick_check: ok"), "{stdout}");
    assert!(
        stdout.contains("attempts: prepared=0 dispatched=1"),
        "{stdout}"
    );

    let exact = Command::new(BIN)
        .arg("attempt")
        .arg(&path)
        .args(["--attempt-id", "patt_ambiguous", "--json"])
        .output()
        .unwrap();
    assert!(
        exact.status.success(),
        "{}",
        String::from_utf8_lossy(&exact.stderr)
    );
    let exact: Value = serde_json::from_slice(&exact.stdout).unwrap();
    assert_eq!(exact["attempt"]["status"], "outcome_unknown");
    assert_eq!(exact["transitions"][1]["to_status"], "outcome_unknown");

    let ambiguous = Command::new(BIN)
        .arg("ambiguous")
        .arg(&path)
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        ambiguous.status.success(),
        "{}",
        String::from_utf8_lossy(&ambiguous.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&ambiguous.stdout).unwrap(),
        json!({"attempts": [exact]})
    );
    drop(journal);
}

/// Missing files and garbage files fail cleanly with a nonzero exit and an error on
/// stderr — never a crash or a hang.
#[tokio::test]
async fn missing_and_garbage_files_fail_cleanly() {
    let fixture = journal_fixture("cli-errors");
    let dir = fixture.path();

    let missing = dir.join("absent.db");
    let out = Command::new(BIN)
        .arg("inspect")
        .arg(&missing)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("error:"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let garbage = dir.join("garbage.db");
    std::fs::write(&garbage, b"not a database").unwrap();
    let out = Command::new(BIN)
        .arg("inspect")
        .arg(&garbage)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("error:"));
}
