//! `rb-node` — the ReasonBraid node worker (`PHASE-0.6.2`).
//!
//! The demo/development worker: reconcile against the control plane, poll the
//! inbox tail, execute thread work items behind the configured fake adapter, and
//! emit `work_result` events. The journal is the durable half (WAL +
//! `synchronous=FULL`); killing this process and restarting it on the same journal
//! recovers dispatched-but-unresolved attempts as `outcome_unknown` — bounded,
//! visible, never silently retried.

use std::path::PathBuf;
use std::time::Duration;

use clap::Parser;
use reasonbraid_adapter::{
    AdapterCapabilities, CancellationStrength, FakeAdapter, PolicyInjectionMode, ScriptStep,
    StatusLookupSpec,
};
use reasonbraid_core::BudgetDimensions;
use reasonbraid_node::{reconcile_backoff, LocalBudget, Node, NodeChannel, Worker};

#[derive(Debug, Parser)]
#[command(name = "rb-node", version, about = "ReasonBraid node worker (Phase 0)")]
struct Args {
    /// Path to the node's SQLite journal file.
    #[arg(long)]
    journal: PathBuf,

    /// Control-plane base URL.
    #[arg(long, default_value = "http://127.0.0.1:4310")]
    server: String,

    /// The node id — in the dev profile, the agent role wire id this node serves.
    #[arg(long)]
    node_id: String,

    /// The fake adapter's script (a JSON array of ScriptStep, e.g.
    /// `[{"step":"emit_chunk","chunk":"..."},{"step":"complete"}]`).
    #[arg(long, value_name = "JSON")]
    fake_script: String,

    /// The fake adapter's status lookup spec (JSON; default: unsupported).
    #[arg(long, default_value = r#"{"kind":"unsupported"}"#, value_name = "JSON")]
    status_lookup: String,

    /// The node's LOCAL budget ceiling (JSON BudgetDimensions). The server-side
    /// ceiling and reservation are the durable counterpart; this bounds the
    /// node's own headroom.
    #[arg(
        long,
        default_value = r#"{"calls":1000,"input_tokens":1000000,"output_tokens":1000000,"wall_clock_seconds":3600}"#,
        value_name = "JSON"
    )]
    local_ceiling: String,

    /// Poll interval in milliseconds between channel tails.
    #[arg(long, default_value_t = 500)]
    poll_ms: u64,

    /// Lease heartbeat cadence in milliseconds (the `.1.2.2` lease TTL is 60 s;
    /// this default renews it 4× per TTL).
    #[arg(long, default_value_t = 15_000)]
    heartbeat_ms: u64,

    /// A one-time enrollment token issued by the control plane
    /// (`rb node issue-token`); when present, the node enrolls BEFORE reconciling.
    #[arg(long)]
    enroll_token: Option<String>,

    /// The token's nonce (printed by `rb node issue-token`).
    #[arg(long)]
    enroll_nonce: Option<String>,

    /// The host claim the token was bound to (default: `dev-host`).
    #[arg(long, default_value = "dev-host")]
    host_claim: String,

    /// Ignored since channel version 6 (`PHASE-8.6.4.5.2`): the node proves itself
    /// with the workload certificate its enrolment returns, and a version-6
    /// enrolment carries no secret. Accepted, with a warning, so existing scripts
    /// keep working until channel version 5 leaves the server's window.
    #[arg(long, value_name = "IGNORED")]
    node_secret: Option<String>,

    /// §8.1 incarnation fact (`.1.6.1`): the provider backend the node starts
    /// with (e.g. `anthropic`, `openai`, `fake`).
    #[arg(long)]
    provider: Option<String>,

    /// §8.1 incarnation fact: the model the node starts with.
    #[arg(long)]
    model: Option<String>,

    /// §8.1 incarnation fact: the harness/adapter family (`claude`, `codex`,
    /// `fake`, …).
    #[arg(long)]
    harness: Option<String>,

    /// §8.1 incarnation fact: free-form configuration (JSON, stored verbatim).
    #[arg(long, value_name = "JSON")]
    config: Option<String>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    if args.node_secret.is_some() {
        eprintln!(
            "rb-node: --node-secret is ignored since channel version 6: the node proves itself \
             with its workload certificate. Remove it; it goes when channel version 5 leaves \
             the server's window."
        );
    }

    let script: Vec<ScriptStep> = serde_json::from_str(&args.fake_script)
        .map_err(|e| format!("--fake-script is not a ScriptStep array: {e}"))?;
    let lookup: StatusLookupSpec = serde_json::from_str(&args.status_lookup)
        .map_err(|e| format!("--status-lookup is not a StatusLookupSpec: {e}"))?;
    let ceiling: BudgetDimensions = serde_json::from_str(&args.local_ceiling)
        .map_err(|e| format!("--local-ceiling is not BudgetDimensions JSON: {e}"))?;

    // Capabilities follow the declared lookup: a provider that can prove results
    // exposes a request id (the fake does exactly this).
    let capabilities = AdapterCapabilities {
        streaming: true,
        cancellation: CancellationStrength::BestEffort,
        provider_idempotency: false,
        status_lookup: !matches!(lookup, StatusLookupSpec::Unsupported),
        tool_support: false,
        policy_injection: PolicyInjectionMode::None,
    };
    let adapter = FakeAdapter::new(script, lookup, capabilities);

    // Enrollment (`.1.2.1`): when a token is provided, consume it BEFORE any
    // channel traffic. The token is the credential, and the CHANNEL identity is
    // the workload certificate issued by the response (`.1.2.2`); a version-6
    // enrolment carries no secret (`PHASE-8.6.4.5.2`).
    if let Some(token) = &args.enroll_token {
        let nonce = args.enroll_nonce.as_deref().unwrap_or_else(|| {
            eprintln!("rb-node: --enroll-token requires --enroll-nonce");
            std::process::exit(1);
        });
        let channel = NodeChannel::for_enrollment(&args.server, args.node_id.clone());
        let config: Option<serde_json::Value> = args
            .config
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(|e| format!("--config is not JSON: {e}"))?;
        let enroll_resp = channel
            .enroll_with_facts(
                token,
                &args.node_id,
                &args.host_claim,
                nonce,
                args.provider.as_deref(),
                args.model.as_deref(),
                args.harness.as_deref(),
                config.as_ref(),
            )
            .await
            .map_err(|e| format!("rb-node: enrollment failed: {e}"))?;
        // Persist the workload certificate beside the journal (`.1.2.1`,
        // ADR-007): the `.1.2.2` handshake signs its proof with this key.
        save_workload_identity(&args.journal, &enroll_resp)
            .map_err(|e| format!("rb-node: could not store the workload certificate: {e}"))?;
        eprintln!(
            "rb-node: {} enrolled on host claim `{}` (cert fingerprint {})",
            args.node_id,
            args.host_claim,
            enroll_resp
                .get("cert_fingerprint")
                .and_then(|v| v.as_str())
                .unwrap_or("<unknown>")
        );
    }

    // The workload identity lives beside the journal (`cert.der` + `key.der`);
    // the handshake signs with it. Without the files the node cannot prove
    // itself — enroll first (or restore the node-local files).
    let (cert_der, key) = load_workload_identity(&args.journal)
        .map_err(|e| format!("rb-node: could not load the workload certificate: {e}"))?;

    let node = Node::open(
        &args.journal,
        &args.server,
        args.node_id.clone(),
        cert_der,
        key,
    )
    .await?;
    node.reconcile().await?;
    eprintln!("rb-node: {} reconciled with {}", args.node_id, args.server);

    // The lease heartbeat (`.1.2.2`): keep the server-side lease alive while the
    // process runs. A refused heartbeat (fenced by a newer handshake, or expired)
    // only logs: the worker's poll fails on the same condition and the main loop's
    // reconcile re-handshakes — the shared channel picks the fresh token up.
    let heartbeat_channel = node.channel().clone();
    let heartbeat_ms = args.heartbeat_ms;
    tokio::spawn(async move {
        loop {
            if let Err(e) = heartbeat_channel.heartbeat().await {
                eprintln!("rb-node: heartbeat refused ({e}) — awaiting re-handshake");
            }
            tokio::time::sleep(Duration::from_millis(heartbeat_ms)).await;
        }
    });

    let worker = Worker::new(
        node.clone(),
        adapter,
        LocalBudget::new(ceiling),
        Duration::from_millis(args.poll_ms),
    );

    loop {
        let reason = match worker.run().await {
            Ok(()) => unreachable!("the work loop runs until an error"),
            // A channel failure, or a dispatch refused on a node a failed
            // reconcile left `Offline` (`SIGNOFF-REPAIR.4.4.4.2.2`): reconcile
            // (re-emitting anything pending with its ORIGINAL id) and resume —
            // nothing accepted is lost, nothing duplicated, and the work the
            // worker declined to start is not abandoned.
            Err(e) if e.calls_for_reconcile() => e.to_string(),
            Err(e) => {
                eprintln!("rb-node: fatal worker error: {e}");
                std::process::exit(1);
            }
        };
        eprintln!("rb-node: {reason} — reconciling");
        // Retry the RECONCILE until it succeeds, backing off
        // (`SIGNOFF-REPAIR.4.4.5.3`); the count restarts with each recovery.
        let mut failures = 0u32;
        while let Err(e) = node.reconcile().await {
            let wait = reconcile_backoff(failures);
            failures = failures.saturating_add(1);
            eprintln!("rb-node: reconcile failed ({e}) — retrying in {wait:?}");
            tokio::time::sleep(wait).await;
        }
        eprintln!("rb-node: reconciled");
    }
}

/// Decode a hex string (the server ships DER as hex — the codebase hand-rolls
/// hex rather than taking a dependency).
fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd-length hex".to_string());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

/// Persist the workload certificate beside the journal (`PHASE-2.1.2.1`,
/// ADR-007): `cert.der` + `key.der` in the journal's directory. The files are
/// node-local state (the journal's own volume — §13); the `.1.2.2` handshake
/// loads them to sign its proof.
fn save_workload_identity(
    journal_path: &std::path::Path,
    enroll: &serde_json::Value,
) -> Result<(), String> {
    let dir = journal_path
        .parent()
        .ok_or_else(|| "the journal path has no parent directory".to_string())?;
    let cert = enroll
        .get("cert_der")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "the enroll response lacks cert_der".to_string())?;
    let key = enroll
        .get("key_der")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "the enroll response lacks key_der".to_string())?;
    std::fs::write(dir.join("cert.der"), hex_decode(cert)?).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("key.der"), hex_decode(key)?).map_err(|e| e.to_string())?;
    Ok(())
}

/// Load the workload identity (`cert.der` + `key.der`) beside the journal —
/// the files `save_workload_identity` persists at enrollment.
fn load_workload_identity(
    journal_path: &std::path::Path,
) -> Result<(Vec<u8>, rcgen::KeyPair), String> {
    let dir = journal_path
        .parent()
        .ok_or_else(|| "the journal path has no parent directory".to_string())?;
    let cert = std::fs::read(dir.join("cert.der")).map_err(|e| format!("missing cert.der: {e}"))?;
    let key_bytes =
        std::fs::read(dir.join("key.der")).map_err(|e| format!("missing key.der: {e}"))?;
    let key = rustls_pki_types::PrivateKeyDer::try_from(key_bytes).map_err(|e| e.to_string())?;
    let key = rcgen::KeyPair::from_der_and_sign_algo(&key, &rcgen::PKCS_ECDSA_P256_SHA256)
        .map_err(|e| e.to_string())?;
    Ok((cert, key))
}
