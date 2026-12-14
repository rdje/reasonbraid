//! End-to-end CLI proof (`PHASE-0.6.1`): the REAL `rb` binary drives the whole WP6
//! flow — enroll, create thread, invite, contribute, challenge, revise, close,
//! inspect — against an in-process control API on live PostgreSQL. The acceptance is
//! exercised mechanically: every inspection happens through CLI output, never
//! through database access. The bootstrap recovery control additionally uses
//! read-only database observations as an independent outcome/identity oracle.
//! The node operator control uses the signed channel and reads its SQLite
//! journal to verify the verdict was applied locally.
//!
//! Run with `scripts/run_pg_tests.sh` (DATABASE_URL-gated; skips offline so
//! `make check` stays green).

#![cfg(any(target_os = "linux", target_os = "macos"))]

#[path = "../../reasonbraid-server/tests/support/mod.rs"]
mod pg_test_support;

#[path = "../../reasonbraid-server/tests/support/cleanup.rs"]
mod pg_cleanup;

#[path = "support/participant_removal.rs"]
mod participant_removal;

use std::net::SocketAddr;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{
    decode_identity_hex, load_workload_identity, persist_workload_identity, Node, NodeChannel,
    NodeEnrollResponse,
};
use reasonbraid_server::{api_router, ca::ensure_server_ca, node_router, NodeChannelState};
use serde_json::{json, Value};
use sqlx::PgPool;

static E2E_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn e2e_guard() -> tokio::sync::MutexGuard<'static, ()> {
    E2E_LOCK
        .get_or_init(|| tokio::sync::Mutex::new(()))
        .lock()
        .await
}

async fn pool() -> Option<PgPool> {
    let pool = pg_test_support::pool().await?;
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("apply migrations");
    // This suite exclusively owns these tables for its duration (FK order).
    pg_cleanup::delete_tables(
        &pool,
        &[
            "outbox_delivery",
            "outbox",
            "node_events",
            "node_inbox_cursors",
            "node_inbox",
            "budget_reservations",
            "budget_ceilings",
            "spend_breakers",
            "administrative_effects",
            "node_enrollment_tokens",
            "role_retirements",
            "mailbox_allocations",
            "mailbox_local_bindings",
            "mailbox_corrections",
            "mailbox_answers",
            "mailbox_report_receipts",
            "mailbox_command_accounting",
            "mailbox_scan_positions",
            "mailbox_claim_receipts",
            "mailbox_commands",
            "mailbox_handlings",
            "mailbox_message_lineage",
            "mailbox_roots",
            "mailbox_policy_versions",
            "authorization_records",
            "authority_grants",
            "enrollments",
            "enrollment_boundaries",
            "node_enroll_audit",
            "node_keys",
            "node_certificates",
            "server_ca",
            "node_leases",
            "runs",
            "incarnations",
            "node_ambiguous_attempts",
            "node_proof_nonces",
            "nodes",
            "hosts",
            "profile_versions",
            "agent_profiles",
            "recruitment_panels",
            "recruitment_responses",
            "recruitment_offers",
            "recruitment_calls",
            "card_imports",
            "role_messages",
            "message_refusals",
            "mailbox_broadcast_receipts",
            "agent_roles",
            "human_principals",
            "evidence_citations",
            "claim_assessments",
            "derivations",
            "evidence_snapshots",
            "reference_registrations",
            "resource_references",
            "quota_events",
            "usage_quotas",
            "federation_agreements",
            "cross_domain_receipts",
            "mcp_listen_state",
            "tenant_bootstrap_requests",
            "routing_recommendations",
            "routing_resolutions",
            "policy_reviews",
            "policy_outcomes",
            "policy_corrections",
            "policy_drift",
            "policy_publications",
            "policy_projections",
            "policy_approvals",
            "policy_decisions",
            "policy_proposals",
            "storm_refusals",
            "resolution_refusals",
            "tenants",
            "idempotency",
            "event_log",
            "aggregate_state",
        ],
    )
    .await
    .expect("purge checked fixture plan");
    Some(pool)
}

struct TestServer {
    addr: SocketAddr,
    handle: Option<tokio::task::JoinHandle<()>>,
}

impl TestServer {
    async fn start(pool: &PgPool) -> Self {
        Self::start_at(pool, "127.0.0.1:0".parse().unwrap()).await
    }

    /// A fresh router and application state on `addr`: after `finish`, the same
    /// address is a restarted server as the CLI's recovery sees it.
    async fn start_at(pool: &PgPool, addr: SocketAddr) -> Self {
        Self::serve(api_router(pool.clone()), addr).await
    }

    async fn serve(router: axum::Router, addr: SocketAddr) -> Self {
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .expect("bind loopback port");
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            axum::serve(listener, router).await.expect("serve");
        });
        Self {
            addr,
            handle: Some(handle),
        }
    }
    async fn finish(mut self) {
        let handle = self.handle.take().unwrap();
        handle.abort();
        let result = handle.await;
        assert!(
            matches!(result, Err(ref error) if error.is_cancelled()),
            "owned server shutdown: {result:?}"
        );
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        if let Some(handle) = &self.handle {
            handle.abort();
        }
    }
}

/// One invocation of the REAL rb binary.
struct Rb {
    server: String,
    state_dir: PathBuf,
}

impl Rb {
    fn new(server: &str, state_dir: PathBuf) -> Self {
        Self {
            server: server.to_string(),
            state_dir,
        }
    }

    async fn run(&self, args: &[&str]) -> (bool, String, String) {
        let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"))
            .args(args)
            .env("REASONBRAID_SERVER", &self.server)
            .env("REASONBRAID_CLI_STATE", &self.state_dir)
            .env("NO_PROXY", "127.0.0.1,localhost")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("spawn rb");
        let mut stdout = child.stdout.take().unwrap().take(1_048_577);
        let mut stderr = child.stderr.take().unwrap().take(1_048_577);
        let mut out = Vec::new();
        let mut err = Vec::new();
        let observed = timeout(Duration::from_secs(90), async {
            tokio::try_join!(
                stdout.read_to_end(&mut out),
                stderr.read_to_end(&mut err),
                child.wait()
            )
        })
        .await;
        let status = match observed {
            Ok(Ok((_, _, status))) => status,
            failure => {
                let _ = child.start_kill();
                let _ = child.wait().await;
                panic!(
                    "owned rb output/wait failed: {failure:?}; stderr={}",
                    String::from_utf8_lossy(&err)
                );
            }
        };
        assert!(
            out.len() <= 1_048_576 && err.len() <= 1_048_576,
            "owned rb output exceeds fixture limit"
        );
        (
            status.success(),
            String::from_utf8_lossy(&out).into_owned(),
            String::from_utf8_lossy(&err).into_owned(),
        )
    }

    /// Run expecting success; return the parsed --json response.
    async fn json(&self, args: &[&str]) -> Value {
        let (ok, stdout, stderr) = self.run(args).await;
        assert!(ok, "rb {args:?} failed\nstdout: {stdout}\nstderr: {stderr}");
        serde_json::from_str(stdout.trim())
            .unwrap_or_else(|e| panic!("rb {args:?} output is not JSON ({e}): {stdout}"))
    }
}

/// Each test owns exactly one new directory; never delete a prior fixed-name
/// workspace on startup. The repository root is derived at runtime.
struct CliStateFixture(PathBuf);

impl CliStateFixture {
    fn new(name: &str) -> Self {
        let cwd = std::env::current_dir().unwrap();
        let root = cwd
            .ancestors()
            .find(|p| p.join("crates/reasonbraid-cli/Cargo.toml").is_file())
            .unwrap();
        let device = std::fs::metadata(root).unwrap().dev();
        let target = root.join("target");
        let meta = std::fs::symlink_metadata(&target).unwrap();
        assert!(meta.is_dir() && !meta.file_type().is_symlink());
        assert_eq!(meta.dev(), device);
        let base = target.join("cli-writer-controls");
        match std::fs::create_dir(&base) {
            Ok(()) => (),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(error) => panic!("owned CLI fixture base: {error}"),
        }
        let meta = std::fs::symlink_metadata(&base).unwrap();
        assert!(meta.is_dir() && !meta.file_type().is_symlink());
        assert_eq!(meta.dev(), device);
        let path = base.join(format!("e2e-{name}-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for CliStateFixture {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            if std::thread::panicking() {
                eprintln!("owned CLI fixture cleanup failed: {error}");
            } else {
                panic!("owned CLI fixture cleanup failed: {error}");
            }
        }
    }
}

/// Verify operator reads and an exact verdict across the real CLI and signed channel.
#[tokio::test]
async fn the_real_cli_adjudicates_an_enrolled_nodes_attempt() {
    let _guard = e2e_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.unwrap());
    let channel_state = NodeChannelState::new(pool.clone(), Arc::clone(&ca));
    let router = api_router(pool.clone()).merge(node_router(pool, ca));
    let server = TestServer::serve(router, "127.0.0.1:0".parse().unwrap()).await;
    let base = format!("http://{}", server.addr);
    let fixture = CliStateFixture::new("node-adjudication");
    let rb = Rb::new(&base, fixture.0.join("cli"));
    let journal_path = fixture.0.join("node.db");
    let node_id = format!("nod_{}", uuid::Uuid::now_v7());
    let host_claim = "operator-fixture-host";

    let alice = rb.json(&["enroll", "human", "alice", "--json"]).await;
    let tenant = alice["tenant_id"].as_str().unwrap();
    let token = rb
        .json(&[
            "node",
            "issue-token",
            "--node",
            &node_id,
            "--host-claim",
            host_claim,
            "--as",
            "alice",
            "--json",
        ])
        .await;
    let enrollment = NodeChannel::for_enrollment(&base, node_id.clone())
        .enroll(
            token["token_id"].as_str().unwrap(),
            &node_id,
            host_claim,
            token["nonce"].as_str().unwrap(),
        )
        .await
        .expect("consume the CLI-issued enrollment token");
    let enrollment: NodeEnrollResponse = serde_json::from_value(enrollment).unwrap();
    assert_eq!(enrollment.node_id, node_id);
    let cert = decode_identity_hex(&enrollment.cert_der).unwrap();
    let key = decode_identity_hex(&enrollment.key_der).unwrap();
    persist_workload_identity(&journal_path, &cert, &key).unwrap();
    let (cert, key) = load_workload_identity(&journal_path).unwrap();
    let node = Node::open(&journal_path, base, node_id.clone(), cert, key)
        .await
        .unwrap();

    // Queue ordinary transport traffic and let the signed channel journal it.
    // The fixture records an interrupted attempt locally with no provider call.
    let command = "cmd_operator_fixture";
    let attempt = "patt_operator_fixture";
    let cursor = channel_state
        .enqueue(
            &node_id,
            command,
            tenant,
            "thr_00000000-0000-7000-8000-000000000000",
            &json!({"operation": "contribute"}),
        )
        .await
        .unwrap();
    let inbox_args = [
        "node", "inbox", "--node", &node_id, "--as", "alice", "--json",
    ];
    let queued = rb.json(&inbox_args).await;
    assert_eq!(queued["node_id"], node_id);
    assert_eq!(queued["rows"][0]["cursor"], cursor);
    assert_eq!(queued["rows"][0]["command_id"], command);
    assert_eq!(queued["rows"][0]["delivery_state"], "queued");
    assert!(queued["rows"][0]["acknowledged_at"].is_null());

    node.reconcile()
        .await
        .expect("journal and acknowledge the command");
    let presence = rb
        .json(&["node", "presence", "--as", "alice", "--json"])
        .await;
    let entry = &presence["nodes"][0];
    assert_eq!(entry["node_id"], node_id);
    assert_eq!(entry["online"], true);
    assert!(entry["lease_expires_at"].is_string());
    assert!(entry["last_seen_at"].is_string());
    let exact = rb
        .json(&[
            "node", "presence", "--node", &node_id, "--as", "alice", "--json",
        ])
        .await;
    assert_eq!(exact["node_id"], node_id);
    let lease_expiry = |node: &Value| {
        UtcTimestamp::parse_rfc3339(node["lease_expires_at"].as_str().unwrap()).unwrap()
    };
    assert_eq!(lease_expiry(&exact), lease_expiry(entry));
    let received = rb.json(&inbox_args).await;
    assert_eq!(received["rows"][0]["command_id"], command);
    assert_eq!(received["rows"][0]["delivery_state"], "transport_received");
    assert!(received["rows"][0]["acknowledged_at"].is_string());

    let journal = node.journal();
    let operation = journal
        .inspect_command(command)
        .await
        .expect("the channel journaled the command")
        .operation_id
        .expect("the replay created its local operation");
    journal
        .prepare_attempt(attempt, &operation, UtcTimestamp::now())
        .await
        .unwrap();
    journal
        .record_dispatch(attempt, None, UtcTimestamp::now())
        .await
        .unwrap();
    node.reconcile()
        .await
        .expect("report the ambiguous attempt");
    let inspect_args = ["inspect", "ambiguous", "--as", "alice", "--json"];
    let open = rb.json(&inspect_args).await;
    assert_eq!(open["attempts"][0]["node_id"], node_id);
    assert_eq!(open["attempts"][0]["attempt_id"], attempt);
    assert_eq!(open["attempts"][0]["operation_id"], operation);
    assert!(open["attempts"][0]["operator_verdict"].is_null());

    let reason = "the fixture provider log shows no request";
    let verdict = rb
        .json(&[
            "node",
            "adjudicate",
            "--node",
            &node_id,
            "--attempt",
            attempt,
            "--verdict",
            "failed_known",
            "--reason",
            reason,
            "--as",
            "alice",
            "--json",
        ])
        .await;
    assert_eq!(verdict["node_id"], node_id);
    assert_eq!(verdict["attempt_id"], attempt);
    assert_eq!(verdict["verdict"], "failed_known");
    assert_eq!(verdict["applied_by_node"], false);
    let pending = rb.json(&inspect_args).await;
    assert_eq!(pending["attempts"][0]["operator_verdict"], "failed_known");
    assert_eq!(pending["attempts"][0]["operator_reason"], reason);
    assert_eq!(
        pending["attempts"][0]["adjudicated_at"],
        verdict["adjudicated_at"]
    );

    node.reconcile().await.expect("apply the operator verdict");
    let applied = journal.inspect_attempt(attempt).await.unwrap();
    assert_eq!(applied.attempt.operation_id, operation);
    assert_eq!(applied.attempt.status, "failed_known");
    let evidence: Value = serde_json::from_str(&applied.attempt.evidence.unwrap()).unwrap();
    let evidence = evidence["adjudication"].as_str().unwrap();
    let (admission, applied_reason) = evidence
        .strip_prefix("operator adjudication ")
        .and_then(|entry| entry.split_once(": "))
        .expect("node retained the authorization admission and reason");
    assert!(!admission.is_empty());
    assert_eq!(applied_reason, reason);
    let transition = applied.transitions.last().unwrap();
    assert_eq!(transition.from_status, "outcome_unknown");
    assert_eq!(transition.to_status, "failed_known");
    assert_eq!(rb.json(&inspect_args).await["attempts"], json!([]));
    server.finish().await;
}

/// The full WP6 flow, driven only by the real binary's stdout.
#[tokio::test]
async fn the_real_cli_drives_the_whole_flow() {
    let _guard = e2e_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = format!("http://{}", server.addr);
    let fixture = CliStateFixture::new("full-flow");
    let rb = Rb::new(&base, fixture.0.clone());

    // 1. Bootstrap + role enroll (--json for machine-readable ids).
    let alice = rb.json(&["enroll", "human", "alice", "--json"]).await;
    let tenant = alice["tenant_id"].as_str().unwrap().to_string();
    let alice_id = alice["principal_id"].as_str().unwrap().to_string();
    assert!(alice_id.starts_with("hpr_"));
    assert!(alice["boundary_id"].is_string(), "bootstrap boundary");

    let reviewer = rb
        .json(&["enroll", "role", "reviewer", "--tenant", &tenant, "--json"])
        .await;
    let reviewer_id = reviewer["principal_id"].as_str().unwrap().to_string();
    assert!(reviewer_id.starts_with("rol_"));

    // Re-enrolling the same name is an idempotent replay.
    let (ok, stdout, _) = rb
        .run(&["enroll", "role", "reviewer", "--tenant", &tenant])
        .await;
    assert!(ok);
    assert!(
        stdout.contains("already enrolled"),
        "re-enroll is a replay: {stdout}"
    );

    // 2. Create the thread.
    let created = rb
        .json(&[
            "thread",
            "create",
            "--subject",
            "should we ship?",
            "--objective",
            "decide with evidence",
            "--expected-artifact",
            "a go/no-go recommendation",
            "--as",
            "alice",
            "--json",
        ])
        .await;
    let thread_id = created["thread_id"].as_str().unwrap().to_string();
    assert_eq!(created["thread_state"], serde_json::json!("open"));

    // 3. Invite (PENDING) → the reviewer ACCEPTS (`.1.3.1` explicit participants)
    //    → contribute → challenge → revise → close (human-readable output).
    let (ok, stdout, stderr) = rb
        .run(&[
            "thread", "invite", "--thread", &thread_id, "--agent", "reviewer", "--as", "alice",
        ])
        .await;
    assert!(ok, "invite failed: {stderr}");
    assert!(stdout.contains("thread.participant_invited"), "{stdout}");

    let (ok, stdout, stderr) = rb
        .run(&[
            "thread", "accept", "--thread", &thread_id, "--as", "reviewer",
        ])
        .await;
    assert!(ok, "accept failed: {stderr}");
    assert!(stdout.contains("thread.invitation_accepted"), "{stdout}");

    let contributed = rb
        .json(&[
            "thread",
            "contribute",
            "--thread",
            &thread_id,
            "--text",
            "Ship it: the kill-risk experiments are green.",
            "--kind",
            "evidence-reference",
            "--evidence-uri",
            "https://example.org/kill-risk",
            "--as",
            "reviewer",
            "--json",
        ])
        .await;
    assert_eq!(
        contributed["event_type"],
        serde_json::json!("thread.contribution_submitted")
    );
    let contribution_event = contributed["event_id"].as_str().unwrap().to_string();

    // `.1.5.1`: the CLI's kind + evidence flags land on the wire and render in the
    // inspection view — the kebab `--kind evidence-reference` normalizes to the
    // wire's snake_case (`evidence_reference`), the `.1.1.3` profile precedent.
    let inspected = rb
        .json(&["inspect", "thread", &thread_id, "--as", "alice", "--json"])
        .await;
    let contribution = inspected["events"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["event_type"] == serde_json::json!("thread.contribution_submitted"))
        .expect("the contribution event exists");
    assert_eq!(
        contribution["body"]["kind"],
        serde_json::json!("evidence_reference")
    );
    let cited = contribution["body"]["evidence_refs"].as_array().unwrap();
    assert_eq!(cited.len(), 1);
    assert_eq!(
        cited[0]["uri"],
        serde_json::json!("https://example.org/kill-risk")
    );
    // `SIGNOFF-REPAIR.11.14.3.2`: the citation resolves to the §12.1 reference
    // it registered, so the CLI's `--evidence-uri` reaches the evidence store.
    assert!(
        cited[0]["resource_id"]
            .as_str()
            .unwrap_or_default()
            .starts_with("res_"),
        "the citation registers its reference: {contribution}"
    );

    // `.1.5.2`: the human advances the round — the REAL binary drives the verb.
    let (ok, stdout, stderr) = rb
        .run(&[
            "thread",
            "advance-round",
            "--thread",
            &thread_id,
            "--as",
            "alice",
        ])
        .await;
    assert!(ok, "advance failed: {stderr}");
    assert!(stdout.contains("thread.round_advanced"), "{stdout}");

    // `.1.6.1`: the budget read surface — the real binary drives `inspect budget`;
    // the reviewer's accept dispatched a reservation, so the ledger shows a hold.
    let budget = rb
        .json(&["inspect", "budget", &thread_id, "--as", "alice", "--json"])
        .await;
    assert!(
        budget["ceiling"]["ceiling_id"].is_string(),
        "ceiling: {budget}"
    );
    assert!(
        budget["ceiling"]["dimensions"]["calls"].is_number(),
        "the default budget meters calls: {budget}"
    );
    let holds = budget["reservations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["status"] == serde_json::json!("active"))
        .count();
    assert_eq!(
        holds, 1,
        "the accept's dispatch holds one reservation: {budget}"
    );
    let (ok, stdout, stderr) = rb
        .run(&["inspect", "budget", &thread_id, "--as", "alice"])
        .await;
    assert!(ok, "human budget inspect failed: {stderr}");
    assert!(stdout.contains("reservations"), "{stdout}");
    // The inspect gate holds for a role without `thread_inspect` — same gate the
    // page inherits.
    let (ok, _stdout, _stderr) = rb
        .run(&["inspect", "budget", &thread_id, "--as", "reviewer"])
        .await;
    assert!(!ok, "the role has no thread_inspect grant");

    let challenged = rb
        .json(&[
            "thread",
            "challenge",
            "--thread",
            &thread_id,
            "--target",
            &contribution_event,
            "--text",
            "Which experiments, exactly?",
            "--as",
            "alice",
            "--json",
        ])
        .await;
    let challenge_event = challenged["event_id"].as_str().unwrap().to_string();
    assert_eq!(
        challenged["event_type"],
        serde_json::json!("thread.challenge_posted")
    );

    let (ok, stdout, stderr) = rb
        .run(&[
            "thread",
            "revise",
            "--thread",
            &thread_id,
            "--target",
            &challenge_event,
            "--text",
            "The SQLite kill-point sweep and the Codex qualification.",
            "--as",
            "reviewer",
        ])
        .await;
    assert!(ok, "revise failed: {stderr}");
    assert!(stdout.contains("thread.revision_submitted"), "{stdout}");

    let (ok, stdout, stderr) = rb
        .run(&[
            "thread",
            "close",
            "--thread",
            &thread_id,
            "--reason",
            "decision reached",
            "--as",
            "alice",
        ])
        .await;
    assert!(ok, "close failed: {stderr}");
    assert!(stdout.contains("thread.closed"), "{stdout}");
    assert!(stdout.contains("now closed"), "{stdout}");

    // 4. Inspect — through the CLI only (the acceptance).
    let (ok, stdout, stderr) = rb
        .run(&["inspect", "thread", &thread_id, "--as", "alice"])
        .await;
    assert!(ok, "inspect failed: {stderr}");
    assert!(stdout.contains("state: closed"), "{stdout}");
    assert!(stdout.contains("reason: decision reached"), "{stdout}");
    // §26 step 7: the audit view shows what the thread was asked to produce,
    // beside the stop reason (`SIGNOFF-REPAIR.11.4.7.2.1.2.2`).
    assert!(
        stdout.contains("reason: decision reached\nexpected artifact: a go/no-go recommendation\n"),
        "{stdout}"
    );
    assert!(stdout.contains("thread.created"), "{stdout}");
    assert!(stdout.contains("thread.participant_invited"), "{stdout}");
    assert!(stdout.contains("thread.invitation_accepted"), "{stdout}");
    assert!(stdout.contains("thread.contribution_submitted"), "{stdout}");
    assert!(stdout.contains("thread.challenge_posted"), "{stdout}");
    assert!(stdout.contains("thread.revision_submitted"), "{stdout}");
    assert!(stdout.contains("thread.closed"), "{stdout}");
    assert!(stdout.contains("audit:"), "{stdout}");
    assert!(stdout.contains("contributions=1"), "{stdout}");
    assert!(stdout.contains("revisions=1"), "{stdout}");
    assert!(stdout.contains("open_challenges=0"), "{stdout}");
    assert!(
        stdout.contains(&reviewer_id),
        "participants listed: {stdout}"
    );
    assert!(stdout.contains("accepted"), "{stdout}");

    // `.1.5.3`: the honest close — a second thread ends INCONCLUSIVELY with its
    // unresolved register, driven by the REAL binary.
    let honest = rb
        .json(&[
            "thread",
            "create",
            "--subject",
            "honest",
            "--objective",
            "no decision",
            "--as",
            "alice",
            "--json",
        ])
        .await;
    let honest_id = honest["thread_id"].as_str().unwrap().to_string();
    let (ok, stdout, stderr) = rb
        .run(&[
            "thread",
            "close",
            "--thread",
            &honest_id,
            "--reason",
            "did not converge",
            "--outcome",
            "inconclusive",
            "--unresolved",
            "the objection stands",
            "--as",
            "alice",
        ])
        .await;
    assert!(ok, "inconclusive close failed: {stderr}");
    assert!(stdout.contains("thread.closed"), "{stdout}");
    let inspected = rb
        .json(&["inspect", "thread", &honest_id, "--as", "alice", "--json"])
        .await;
    assert_eq!(
        inspected["thread"]["state"]["state"],
        serde_json::json!("inconclusive")
    );
    let close_event = inspected["events"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["event_type"] == serde_json::json!("thread.closed"))
        .expect("the close event exists");
    // `.2.4.1`: the legacy wire word is the accepted alias — the event
    // persists the CANONICAL terminal (the aliases never persist).
    assert_eq!(
        close_event["body"]["outcome"],
        serde_json::json!("deadlocked")
    );
    assert_eq!(
        close_event["body"]["unresolved"],
        serde_json::json!(["the objection stands"])
    );

    let (ok, stdout, stderr) = rb.run(&["inspect", "threads", "--as", "alice"]).await;
    assert!(ok, "inspect threads failed: {stderr}");
    assert!(stdout.contains(&thread_id), "{stdout}");

    // 5. The thread stays inspectable through the API for the OTHER enrolled
    //    principal too (thread_inspect is granted to the role? no — the role's
    //    grant is thread_contribute only; inspection by the role is DENIED).
    let (ok, _, stderr) = rb
        .run(&["inspect", "thread", &thread_id, "--as", "reviewer"])
        .await;
    assert!(!ok, "the role has no thread_inspect grant");
    assert!(stderr.contains("unauthorized"), "{stderr}");

    // 6. `PHASE-1.1.3`: the typed create flags and the cancel terminal, driven by
    //    the REAL binary — cancel is inspectable through the CLI only.
    let (ok, stdout, stderr) = rb
        .run(&[
            "thread",
            "create",
            "--subject",
            "typed and doomed",
            "--objective",
            "profile and cancel",
            "--classification",
            "confidential",
            "--workflow-profile",
            "critique",
            "--as",
            "alice",
        ])
        .await;
    assert!(ok, "typed create failed: {stderr}");
    assert!(stdout.contains("created thread"), "{stdout}");
    let second = stdout
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(2))
        .expect("created thread id")
        .to_string();

    let (ok, stdout, stderr) = rb
        .run(&["inspect", "thread", &second, "--as", "alice"])
        .await;
    assert!(ok, "inspect typed thread failed: {stderr}");
    assert!(stdout.contains("state: open"), "{stdout}");

    let (ok, stdout, stderr) = rb
        .run(&[
            "thread",
            "cancel",
            "--thread",
            &second,
            "--reason",
            "no longer needed",
            "--as",
            "alice",
        ])
        .await;
    assert!(ok, "cancel failed: {stderr}");
    assert!(stdout.contains("thread.cancelled"), "{stdout}");
    assert!(stdout.contains("now cancelled"), "{stdout}");

    let (ok, stdout, stderr) = rb
        .run(&["inspect", "thread", &second, "--as", "alice"])
        .await;
    assert!(ok, "inspect cancelled failed: {stderr}");
    assert!(stdout.contains("state: cancelled"), "{stdout}");
    assert!(stdout.contains("cancelled: no longer needed"), "{stdout}");
    assert!(stdout.contains("thread.cancelled"), "{stdout}");
    server.finish().await;
    pool.close().await;
}

/// Deny-by-default at the CLI: a role without `thread_create` gets a typed refusal,
/// and nothing is created.
#[tokio::test]
async fn the_cli_surfaces_typed_denials() {
    let _guard = e2e_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = format!("http://{}", server.addr);
    let fixture = CliStateFixture::new("denials");
    let rb = Rb::new(&base, fixture.0.clone());

    let alice = rb.json(&["enroll", "human", "alice", "--json"]).await;
    let tenant = alice["tenant_id"].as_str().unwrap().to_string();
    rb.run(&["enroll", "role", "reviewer", "--tenant", &tenant])
        .await;

    let (ok, stdout, stderr) = rb
        .run(&[
            "thread",
            "create",
            "--subject",
            "s",
            "--objective",
            "o",
            "--as",
            "reviewer",
        ])
        .await;
    assert!(!ok, "the reviewer cannot create threads\nstdout: {stdout}");
    assert!(stderr.contains("unauthorized"), "typed denial: {stderr}");
    assert!(
        stderr.contains("denied"),
        "the denial names its audit record: {stderr}"
    );

    // The CLI also fails loudly on a bad verb target (invalid transition), and the
    // state dir stays consistent for the next invocation.
    let (ok, _, stderr) = rb
        .run(&[
            "inspect",
            "thread",
            "thr_00000000-0000-7000-8000-000000000099",
            "--as",
            "alice",
        ])
        .await;
    assert!(!ok);
    assert!(stderr.contains("scope_hidden"), "{stderr}");
    server.finish().await;
    pool.close().await;
}

/// `SIGNOFF-REPAIR.11.76`: every workflow profile `rb thread create --help`
/// offers starts a thread, and the default it names is the one a thread created
/// without the flag runs. The help offered `single-agent`, `blind-independent`,
/// `critique-revise` and `moderator` from Phase 1, when the server held a fixed
/// list; the registry replaced that list the next day (`PHASE-5.1.2`), and the
/// server refused all four from then on. So the names are read from the help
/// the binary prints, never listed here: the help cannot offer a name this test
/// does not try.
#[tokio::test]
async fn every_workflow_profile_the_help_offers_starts_a_thread() {
    let _guard = e2e_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = format!("http://{}", server.addr);
    let fixture = CliStateFixture::new("profiles");
    let rb = Rb::new(&base, fixture.0.clone());

    let (ok, help, stderr) = rb.run(&["thread", "create", "--help"]).await;
    assert!(ok, "the help prints: {stderr}");
    // The `--workflow-profile` entry, with clap's line wrapping undone: from the
    // flag to the next one.
    let words: Vec<&str> = help.split_whitespace().collect();
    let start = words
        .iter()
        .position(|word| *word == "--workflow-profile")
        .expect("the help documents --workflow-profile");
    let end = words[start + 1..]
        .iter()
        .position(|word| word.starts_with("--"))
        .map_or(words.len(), |at| start + 1 + at);
    let entry = words[start..end].join(" ");
    // Every backticked profile name, in order and once each; the one followed by
    // "(the default)" is the default.
    let parts: Vec<&str> = entry.split('`').collect();
    let mut offered: Vec<&str> = Vec::new();
    let mut default = None;
    for (at, name) in parts.iter().enumerate().skip(1).step_by(2) {
        let is_name = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '_' || c == '-');
        if !is_name {
            continue;
        }
        if !offered.contains(name) {
            offered.push(name);
        }
        if parts
            .get(at + 1)
            .is_some_and(|after| after.starts_with(" (the default)"))
        {
            default = Some(*name);
        }
    }
    assert!(!offered.is_empty(), "the help names no profile: {entry}");
    // And it offers every built-in the registry holds: the help says which the
    // built-ins are, so one left out would be a false sentence nothing caught.
    let built_ins: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT profile_id FROM workflow_profiles WHERE built_in ORDER BY profile_id",
    )
    .fetch_all(&pool)
    .await
    .expect("read the built-in profiles");
    assert!(!built_ins.is_empty(), "the registry holds no built-in");
    for built_in in &built_ins {
        assert!(
            offered
                .iter()
                .any(|name| name.replace('-', "_") == *built_in),
            "the help does not offer the built-in `{built_in}`: {entry}"
        );
    }

    rb.json(&["enroll", "human", "alice", "--json"]).await;
    let profile_of = |created: Value| {
        let rb = &rb;
        async move {
            let thread_id = created["thread_id"].as_str().unwrap().to_string();
            let inspected = rb
                .json(&["inspect", "thread", &thread_id, "--as", "alice", "--json"])
                .await;
            inspected["thread"]["state"]["workflow_profile"].clone()
        }
    };
    for name in &offered {
        let (ok, stdout, stderr) = rb
            .run(&[
                "thread",
                "create",
                "--subject",
                name,
                "--objective",
                "start a thread on a profile the help offers",
                "--workflow-profile",
                name,
                "--as",
                "alice",
                "--json",
            ])
            .await;
        assert!(
            ok,
            "the help offers `{name}`, and creating a thread on it failed\n\
             stdout: {stdout}\nstderr: {stderr}"
        );
        let created: Value = serde_json::from_str(stdout.trim()).expect("the create answers JSON");
        assert_eq!(
            profile_of(created).await,
            serde_json::json!(name.replace('-', "_")),
            "the thread runs the profile `{name}` names"
        );
    }

    let default = default.unwrap_or_else(|| panic!("the help names no default: {entry}"));
    let created = rb
        .json(&[
            "thread",
            "create",
            "--subject",
            "no profile named",
            "--objective",
            "take the default",
            "--as",
            "alice",
            "--json",
        ])
        .await;
    assert_eq!(
        profile_of(created).await,
        serde_json::json!(default.replace('-', "_")),
        "a thread created without the flag runs the default the help names"
    );
    server.finish().await;
    pool.close().await;
}

/// A restored real request recovers the database's original outcome, while a
/// deliberately fresh invocation creates a new tenant. This is restoration,
/// not a claim that this test physically interrupts a server commit or response.
#[tokio::test]
async fn bootstrap_recovery_matches_server_outcomes_and_preserves_fresh_intent() {
    use reasonbraid_cli::{BootstrapRecovery, StateFile};

    let _guard = e2e_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = format!("http://{}", server.addr);
    let fixture = CliStateFixture::new("bootstrap");
    let restored_fixture = CliStateFixture::new("bootstrap-restored");
    let rb = Rb::new(&base, fixture.0.clone());
    let restored_rb = Rb::new(&base, restored_fixture.0.clone());
    let first = rb.json(&["enroll", "human", "alice", "--json"]).await;
    assert_eq!(first["recovery_source"], "server");
    assert_eq!(first["replayed"], false);
    let key = first["bootstrap_request_id"].as_str().unwrap();
    let stored: Value =
        sqlx::query_scalar("SELECT outcome FROM tenant_bootstrap_requests WHERE request_id=$1")
            .bind(key)
            .fetch_one(&pool)
            .await
            .unwrap();
    let mut wire = first.clone();
    wire.as_object_mut().unwrap().remove("recovery_source");
    assert_eq!(stored, wire);

    let state = StateFile::load(&fixture.0).unwrap();
    let recovery = state.bootstrap.unwrap();
    assert!(recovery.pending.is_none());
    let completed = recovery.completed.unwrap();
    assert_eq!(serde_json::to_value(&completed.outcome).unwrap(), stored);
    StateFile {
        version: 2,
        bootstrap: Some(BootstrapRecovery {
            pending: Some(completed.request),
            completed: None,
        }),
        ..StateFile::default()
    }
    .save(&restored_fixture.0)
    .unwrap();
    let replay = restored_rb
        .json(&["enroll", "human", "alice", "--resume-bootstrap", "--json"])
        .await;
    assert_eq!(replay["recovery_source"], "server");
    assert_eq!(replay["replayed"], true);
    for field in [
        "bootstrap_request_id",
        "kind",
        "name",
        "principal_id",
        "tenant_id",
        "boundary_id",
        "grant_id",
    ] {
        assert_eq!(replay[field], stored[field]);
    }
    let recovered = rb
        .json(&["enroll", "human", "alice", "--resume-bootstrap", "--json"])
        .await;
    assert_eq!(recovered["recovery_source"], "local_receipt");
    assert_eq!(recovered["replayed"], false);
    assert_eq!(recovered["bootstrap_request_id"], key);
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM tenants), (SELECT count(*) FROM tenant_bootstrap_requests)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (1, 1));

    let fresh = rb.json(&["enroll", "human", "alice", "--json"]).await;
    assert_eq!(fresh["recovery_source"], "server");
    assert_eq!(fresh["replayed"], false);
    for field in [
        "bootstrap_request_id",
        "principal_id",
        "tenant_id",
        "boundary_id",
        "grant_id",
    ] {
        assert_ne!(fresh[field], first[field]);
    }
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM tenants), (SELECT count(*) FROM tenant_bootstrap_requests)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (2, 2));
    let original: Value =
        sqlx::query_scalar("SELECT outcome FROM tenant_bootstrap_requests WHERE request_id=$1")
            .bind(key)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(original, stored);
    let current = StateFile::load(&fixture.0).unwrap();
    assert_eq!(current.principals["alice"].tenant, fresh["tenant_id"]);
    let replayed = StateFile::load(&restored_fixture.0).unwrap();
    assert_eq!(replayed.principals["alice"].tenant, first["tenant_id"]);

    // `SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4.1`: the ordinary writer binds its reply to
    // its request, so the real server's reply must pass that binding for the one
    // ordinary route the whole flow does not drive, a human into an existing tenant.
    let tenant = first["tenant_id"].as_str().unwrap();
    let carol = rb
        .json(&["enroll", "human", "carol", "--tenant", tenant, "--json"])
        .await;
    assert_eq!(carol["tenant_id"], first["tenant_id"]);
    assert_eq!(carol["replayed"], false);
    let again = rb
        .json(&["enroll", "human", "carol", "--tenant", tenant, "--json"])
        .await;
    assert_eq!(again["replayed"], true);
    assert_eq!(again["principal_id"], carol["principal_id"]);
    let carol_state = &StateFile::load(&fixture.0).unwrap().principals["carol"];
    assert_eq!(
        (
            carol_state.kind.as_str(),
            carol_state.id.as_str(),
            carol_state.tenant.as_str()
        ),
        ("human", carol["principal_id"].as_str().unwrap(), tenant)
    );
    eprintln!("real bootstrap recovery: one original tenant/request after server+local recovery; two distinct tenants/requests after fresh intent; original outcome unchanged");
    server.finish().await;
    pool.close().await;
}

/// `SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.1`: the recovery guarantee holds across a server
/// restart. The server keeps nothing between requests but its database and its
/// `ApiState`; its one process-global is a telemetry counter. So a new router on
/// the same database and address, with fresh application state, is the restart
/// as the recovery protocol sees it.
#[tokio::test]
async fn bootstrap_recovery_survives_a_server_restart() {
    use reasonbraid_cli::{BootstrapRecovery, StateFile};

    let _guard = e2e_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let addr = server.addr;
    let base = format!("http://{addr}");
    let fixture = CliStateFixture::new("restart");
    let restored_fixture = CliStateFixture::new("restart-restored");
    let rb = Rb::new(&base, fixture.0.clone());
    let restored_rb = Rb::new(&base, restored_fixture.0.clone());
    let first = rb.json(&["enroll", "human", "alice", "--json"]).await;
    let tenant = first["tenant_id"].as_str().unwrap().to_owned();
    let role = rb
        .json(&["enroll", "role", "reviewer", "--tenant", &tenant, "--json"])
        .await;
    // The completed request, restored as pending: the state a CLI is left in when
    // the server committed and the answer never arrived.
    let completed = StateFile::load(&fixture.0)
        .unwrap()
        .bootstrap
        .unwrap()
        .completed
        .unwrap();
    StateFile {
        version: 2,
        bootstrap: Some(BootstrapRecovery {
            pending: Some(completed.request.clone()),
            completed: None,
        }),
        ..StateFile::default()
    }
    .save(&restored_fixture.0)
    .unwrap();
    let counts = || async {
        sqlx::query_as::<_, (i64, i64, i64)>(
            "SELECT (SELECT count(*) FROM tenants), (SELECT count(*) FROM tenant_bootstrap_requests), \
             (SELECT count(*) FROM enrollments)",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    let before = counts().await;

    server.finish().await;
    // During the outage the resend fails as transport and keeps its key.
    let (ok, _, stderr) = restored_rb
        .run(&["enroll", "human", "alice", "--json"])
        .await;
    assert!(!ok && stderr.contains("transport error"), "{stderr}");
    let kept = StateFile::load(&restored_fixture.0)
        .unwrap()
        .bootstrap
        .unwrap();
    assert_eq!(kept.pending.unwrap(), completed.request);

    let restarted = TestServer::start_at(&pool, addr).await;
    assert_eq!(restarted.addr, addr);
    let replay = restored_rb
        .json(&["enroll", "human", "alice", "--json"])
        .await;
    assert_eq!(replay["recovery_source"], "server");
    assert_eq!(replay["replayed"], true);
    for field in [
        "bootstrap_request_id",
        "principal_id",
        "tenant_id",
        "boundary_id",
        "grant_id",
    ] {
        assert_eq!(replay[field], first[field], "{field}");
    }
    let again = rb
        .json(&["enroll", "role", "reviewer", "--tenant", &tenant, "--json"])
        .await;
    assert_eq!(again["replayed"], true);
    assert_eq!(again["principal_id"], role["principal_id"]);
    assert_eq!(counts().await, before);
    let recovered = StateFile::load(&restored_fixture.0).unwrap();
    assert_eq!(recovered.principals["alice"].id, first["principal_id"]);
    assert!(recovered.bootstrap.unwrap().pending.is_none());
    eprintln!("server restart: outage kept the key; restarted server replayed the original outcome; counts {before:?} unchanged");
    restarted.finish().await;
    pool.close().await;
}
