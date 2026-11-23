//! `rb-node` — the ReasonBraid node worker (`PHASE-0.6.2`).
//!
//! The demo/development worker: reconcile against the control plane, poll the
//! inbox tail, execute thread work items behind the configured fake adapter or
//! explicit fixed synthetic task mode, and emit `work_result` events.
//! The journal is the durable half (WAL +
//! `synchronous=FULL`); killing this process and restarting it on the same journal
//! recovers dispatched-but-unresolved attempts as `outcome_unknown` — bounded,
//! visible, never silently retried.

use std::path::PathBuf;
use std::time::Duration;

use clap::Parser;
use reasonbraid_adapter::{
    Adapter, AdapterCapabilities, CancellationStrength, FakeAdapter, PolicyInjectionMode,
    ScriptStep, StatusLookupSpec,
};
use reasonbraid_core::BudgetDimensions;
use reasonbraid_node::{
    decode_identity_hex, load_workload_identity, persist_workload_identity, reconcile_backoff,
    LocalBudget, Node, NodeChannel, StartupDeclaration, Worker,
};
#[cfg(unix)]
use reasonbraid_node::{
    GuestContextTaskWorkerConfig, GuestTaskAdapter, GuestTaskWorkerConfig,
    HeldGuestContextTaskWorkerConfig, HeldGuestTaskWorkerConfig, HeldMailboxWorkerConfig,
    MailboxWorkerConfig, GUEST_MAILBOX_PROFILE, GUEST_TASK_PROFILE,
};

type Error = Box<dyn std::error::Error>;

#[derive(Debug, Parser)]
#[command(name = "rb-node", version, about = "ReasonBraid node worker (Phase 0)")]
struct Args {
    /// Path to the node's SQLite journal file.
    #[arg(long)]
    journal: PathBuf,

    /// Recover and validate the local identity offline; stop all node processes
    /// using this directory before preparing a previous-binary rollback.
    #[arg(long, conflicts_with_all = ["enroll_token", "node_id", "fake_script", "guest_task_config", "mailbox_worker_config", "resume_mailbox", "resume_task"])]
    recover_identity: bool,

    /// Control-plane base URL.
    #[arg(long, default_value = "http://127.0.0.1:4310")]
    server: String,

    /// The node id — in the dev profile, the agent role wire id this node serves.
    #[arg(long, required_unless_present = "recover_identity")]
    node_id: Option<String>,

    /// The fake adapter's script (a JSON array of ScriptStep, e.g.
    /// `[{"step":"emit_chunk","chunk":"..."},{"step":"complete"}]`).
    #[arg(
        long,
        value_name = "JSON",
        required_unless_present_any = ["recover_identity", "guest_task_config", "resume_task", "guest_context_task_config", "resume_context_task"]
    )]
    fake_script: Option<String>,

    /// The fake adapter's status lookup spec (JSON; default: unsupported).
    #[arg(long, value_name = "JSON")]
    status_lookup: Option<String>,

    /// Fixed synthetic task mode: protected repository-relative version1 JSON.
    /// Each startup requires enrollment to record its configuration declaration.
    #[arg(long, value_name = "REPO_PATH",
        conflicts_with_all = ["fake_script", "status_lookup", "recover_identity",
            "provider", "model", "harness", "config"],
        requires_all = ["enroll_token", "enroll_nonce"])]
    guest_task_config: Option<String>,

    /// Resume the fixed Task mode with the existing journal and private identity.
    /// Hold protected settings and compare the actual enrolled declaration.
    #[arg(long, value_name = "REPO_PATH",
        conflicts_with_all = ["guest_task_config", "mailbox_worker_config", "resume_mailbox",
            "fake_script", "status_lookup", "recover_identity", "provider", "model",
            "harness", "config", "enroll_token", "enroll_nonce"])]
    resume_task: Option<String>,

    /// Fixed original context mode: protected repository-relative version2 JSON.
    /// Fresh enrollment records configured-only synthetic facts, not authority.
    #[arg(long, value_name = "REPO_PATH",
        conflicts_with_all = ["guest_task_config", "resume_task", "resume_context_task",
            "mailbox_worker_config", "resume_mailbox", "fake_script", "status_lookup",
            "recover_identity", "provider", "model", "harness", "config"],
        requires_all = ["enroll_token", "enroll_nonce"])]
    guest_context_task_config: Option<String>,

    /// Resume original context mode with the existing private identity/journal.
    #[arg(long, value_name = "REPO_PATH",
        conflicts_with_all = ["guest_context_task_config", "guest_task_config", "resume_task",
            "mailbox_worker_config", "resume_mailbox", "fake_script", "status_lookup",
            "recover_identity", "provider", "model", "harness", "config",
            "enroll_token", "enroll_nonce"])]
    resume_context_task: Option<String>,

    /// Add fixed synthetic mailbox progress to the explicit ordinary fake script.
    /// Fresh enrollment declares protected repository-relative version1 JSON.
    /// Use --resume-mailbox for an existing identity and journal.
    #[arg(long, value_name = "REPO_PATH",
        conflicts_with_all = ["guest_task_config", "recover_identity",
            "provider", "model", "harness", "config"],
        requires_all = ["enroll_token", "enroll_nonce"])]
    mailbox_worker_config: Option<String>,

    /// Resume configured mailbox progress with the existing journal and identity.
    /// Reconcile and compare the actual enrolled declaration before Worker startup.
    #[arg(long, value_name = "REPO_PATH",
        conflicts_with_all = ["mailbox_worker_config", "guest_task_config", "recover_identity",
            "provider", "model", "harness", "config", "enroll_token", "enroll_nonce"])]
    resume_mailbox: Option<String>,

    /// The node's LOCAL budget ceiling (JSON BudgetDimensions). The server-side
    /// ceiling and reservation are the durable counterpart; this bounds the
    /// ordinary adapter/task headroom. Mailbox execution uses its separate
    /// protected local policy and durable mailbox ledger.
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

enum SelectedMode {
    Fake(FakeAdapter),
    #[cfg(unix)]
    Task {
        config: GuestTaskWorkerConfig,
        source: Option<Box<HeldGuestTaskWorkerConfig>>,
    },
    #[cfg(unix)]
    ContextTask {
        settings: Box<HeldGuestContextTaskWorkerConfig>,
    },
    #[cfg(unix)]
    Mailbox {
        adapter: FakeAdapter,
        settings: Box<HeldMailboxWorkerConfig>,
    },
}

struct EnrollmentFacts {
    provider: Option<String>,
    model: Option<String>,
    harness: Option<String>,
    config: Option<serde_json::Value>,
}

impl SelectedMode {
    fn from_args(args: &Args, ceiling: &BudgetDimensions) -> Result<Self, Error> {
        if let Some(path) = args
            .guest_context_task_config
            .as_deref()
            .or(args.resume_context_task.as_deref())
        {
            #[cfg(unix)]
            {
                let flag = if args.resume_context_task.is_some() {
                    "--resume-context-task"
                } else {
                    "--guest-context-task-config"
                };
                let settings = GuestContextTaskWorkerConfig::hold_file(path)
                    .map_err(|error| format!("{flag} refused: {error}"))?;
                if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
                    return Err("rb-node: guest context task requires Darwin arm64".into());
                }
                if [
                    ceiling.calls,
                    ceiling.input_tokens,
                    ceiling.output_tokens,
                    ceiling.wall_clock_seconds,
                ]
                .iter()
                .any(Option::is_none)
                {
                    return Err("rb-node: guest context task local ceiling must be finite".into());
                }
                return Ok(Self::ContextTask {
                    settings: Box::new(settings),
                });
            }
            #[cfg(not(unix))]
            {
                let _ = (path, ceiling);
                return Err("rb-node: guest context task requires Darwin arm64".into());
            }
        }
        if let Some(path) = args
            .guest_task_config
            .as_deref()
            .or(args.resume_task.as_deref())
        {
            #[cfg(unix)]
            {
                let (config, source) = if args.resume_task.is_some() {
                    let held = GuestTaskWorkerConfig::hold_file(path)
                        .map_err(|e| format!("--resume-task refused: {e}"))?;
                    (held.config().clone(), Some(Box::new(held)))
                } else {
                    let config = GuestTaskWorkerConfig::load_file(path)
                        .map_err(|e| format!("--guest-task-config refused: {e}"))?;
                    (config, None)
                };
                if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
                    return Err("rb-node: guest task requires Darwin arm64".into());
                }
                if [
                    ceiling.calls,
                    ceiling.input_tokens,
                    ceiling.output_tokens,
                    ceiling.wall_clock_seconds,
                ]
                .iter()
                .any(Option::is_none)
                {
                    return Err("rb-node: guest task local ceiling must be finite".into());
                }
                return Ok(Self::Task { config, source });
            }
            #[cfg(not(unix))]
            {
                let _ = (path, ceiling);
                return Err("rb-node: guest task requires Darwin arm64".into());
            }
        }
        let script: Vec<ScriptStep> = serde_json::from_str(
            args.fake_script
                .as_deref()
                .expect("clap requires fake or task mode"),
        )
        .map_err(|e| format!("--fake-script is not a ScriptStep array: {e}"))?;
        let lookup: StatusLookupSpec = serde_json::from_str(
            args.status_lookup
                .as_deref()
                .unwrap_or(r#"{"kind":"unsupported"}"#),
        )
        .map_err(|e| format!("--status-lookup is not a StatusLookupSpec: {e}"))?;
        let capabilities = AdapterCapabilities {
            streaming: true,
            cancellation: CancellationStrength::BestEffort,
            provider_idempotency: false,
            status_lookup: !matches!(lookup, StatusLookupSpec::Unsupported),
            tool_support: false,
            policy_injection: PolicyInjectionMode::None,
        };
        let adapter = FakeAdapter::new(script, lookup, capabilities);
        if let Some(path) = args
            .mailbox_worker_config
            .as_deref()
            .or(args.resume_mailbox.as_deref())
        {
            #[cfg(unix)]
            {
                let flag = if args.resume_mailbox.is_some() {
                    "--resume-mailbox"
                } else {
                    "--mailbox-worker-config"
                };
                let settings = MailboxWorkerConfig::hold_file(path)
                    .map_err(|e| format!("{flag} refused: {e}"))?;
                if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
                    return Err("rb-node: mailbox worker requires Darwin arm64".into());
                }
                if [
                    ceiling.calls,
                    ceiling.input_tokens,
                    ceiling.output_tokens,
                    ceiling.wall_clock_seconds,
                ]
                .iter()
                .any(Option::is_none)
                {
                    return Err("rb-node: mailbox worker local ceiling must be finite".into());
                }
                return Ok(Self::Mailbox {
                    adapter,
                    settings: Box::new(settings),
                });
            }
            #[cfg(not(unix))]
            {
                let _ = path;
                return Err("rb-node: mailbox worker requires Darwin arm64".into());
            }
        }
        Ok(Self::Fake(adapter))
    }

    fn check_startup_source(&self) -> Result<(), Error> {
        #[cfg(unix)]
        if let Self::ContextTask { settings } = self {
            settings.check_source().map_err(|error| {
                format!("rb-node: context task startup source changed: {error}")
            })?;
        }
        #[cfg(unix)]
        if let Self::Mailbox { settings, .. } = self {
            settings
                .check_source()
                .map_err(|e| format!("rb-node: mailbox startup source changed: {e}"))?;
        }
        #[cfg(unix)]
        if let Self::Task {
            source: Some(source),
            ..
        } = self
        {
            source
                .check_source()
                .map_err(|e| format!("rb-node: task startup source changed: {e}"))?;
        }
        Ok(())
    }

    fn enrollment_facts(&self, args: &Args) -> Result<EnrollmentFacts, Error> {
        match self {
            Self::Fake(_) => Ok(EnrollmentFacts {
                provider: args.provider.clone(),
                model: args.model.clone(),
                harness: args.harness.clone(),
                config: args
                    .config
                    .as_deref()
                    .map(serde_json::from_str)
                    .transpose()
                    .map_err(|e| format!("--config is not JSON: {e}"))?,
            }),
            #[cfg(unix)]
            Self::Mailbox { settings, .. } => {
                settings
                    .check_source()
                    .map_err(|e| format!("--mailbox-worker-config changed: {e}"))?;
                let maximum = settings.config().call_maximum();
                Ok(EnrollmentFacts {
                    provider: Some("synthetic-loopback".into()),
                    model: Some("reasonbraid-probe-model".into()),
                    harness: Some("codex-0.160.0-serial-mailbox".into()),
                    config: Some(serde_json::json!({
                        "mode": "mailbox_worker", "profile": GUEST_MAILBOX_PROFILE, "version": 1,
                        "transport": "synthetic-loopback-tls", "lineage": "configured-only",
                        "ordinary_work_adapter": "fake", "ordinary_budget": "local-ceiling",
                        "mailbox_budget": "protected-local-policy",
                        "max_calls": settings.config().max_calls(),
                        "call_limits": maximum.dimensions(),
                        "call_request_bytes": maximum.request_bytes(),
                        "call_response_bytes": maximum.response_bytes(),
                    })),
                })
            }
            #[cfg(unix)]
            Self::Task { config, .. } => Ok(EnrollmentFacts {
                provider: Some("synthetic-loopback".into()),
                model: Some("reasonbraid-probe-model".into()),
                harness: Some("codex-0.160.0-serial-task".into()),
                config: Some(serde_json::json!({
                    "mode": "guest_task", "profile": GUEST_TASK_PROFILE, "version": 1,
                    "transport": "synthetic-loopback-tls",
                    "lineage": "configured-only",
                    "turn": {"lifetime_ms": config.lifetime().as_millis(),
                        "limits": config.limits().dimensions(),
                        "request_bytes": config.limits().request_bytes(),
                        "response_bytes": config.limits().response_bytes()},
                    "guest_lifetime_ms": config.preparation().guest().lifetime_ms(),
                    "call_lifetime_ms": config.preparation().policy().lifetime_ms(),
                    "call_limits": config.preparation().policy().maximum().dimensions(),
                    "call_request_bytes": config.preparation().policy().maximum().request_bytes(),
                    "call_response_bytes": config.preparation().policy().maximum().response_bytes(),
                })),
            }),
            #[cfg(unix)]
            Self::ContextTask { settings } => {
                settings.check_source().map_err(|error| {
                    format!("rb-node: context task startup source changed: {error}")
                })?;
                let config = settings.config();
                Ok(EnrollmentFacts {
                    provider: Some("synthetic-loopback".into()),
                    model: Some("reasonbraid-probe-model".into()),
                    harness: Some("codex-0.160.0-serial-task".into()),
                    config: Some(serde_json::json!({
                        "mode":"guest_context_task", "profile":GUEST_TASK_PROFILE,"version":2,
                        "transport":"synthetic-loopback-tls","lineage":"configured-only",
                        "input_version":2,"requires_channel_version":9,"requires_thread_inspect":true,
                        "turn":{"lifetime_ms":config.lifetime().as_millis(),
                            "limits":config.limits().dimensions(),
                            "request_bytes":config.limits().request_bytes(),
                            "response_bytes":config.limits().response_bytes()},
                        "guest_lifetime_ms":config.preparation().guest().lifetime_ms(),
                        "call_lifetime_ms":config.preparation().policy().lifetime_ms(),
                        "call_limits":config.preparation().policy().maximum().dimensions(),
                        "call_request_bytes":config.preparation().policy().maximum().request_bytes(),
                        "call_response_bytes":config.preparation().policy().maximum().response_bytes(),
                    })),
                })
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let args = Args::parse();
    if args.recover_identity {
        load_workload_identity(&args.journal)
            .map_err(|e| format!("rb-node: offline identity recovery refused: {e}"))?;
        eprintln!(
            "rb-node: local identity recovered and validated; no network or provider started"
        );
        return Ok(());
    }
    let node_id = args
        .node_id
        .as_ref()
        .expect("clap requires a node id outside recovery mode");
    let ceiling: BudgetDimensions = serde_json::from_str(&args.local_ceiling)
        .map_err(|e| format!("--local-ceiling is not BudgetDimensions JSON: {e}"))?;
    // Data/platform/headroom checks precede enrollment and any identity write.
    let mode = SelectedMode::from_args(&args, &ceiling)?;
    let resume_kind = if args.resume_mailbox.is_some() {
        Some("mailbox")
    } else if args.resume_task.is_some() {
        Some("task")
    } else if args.resume_context_task.is_some() {
        Some("context-task")
    } else {
        None
    };
    let declaration_kind = resume_kind.or_else(|| {
        args.guest_context_task_config
            .as_ref()
            .map(|_| "context-task")
    });
    let startup_declaration = if declaration_kind.is_some() {
        if let Some(kind) = resume_kind {
            let journal_error =
                || format!("rb-node: --resume-{kind} requires an existing regular journal");
            let metadata = std::fs::symlink_metadata(&args.journal).map_err(|_| journal_error())?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(journal_error().into());
            }
        }
        let facts = mode.enrollment_facts(&args)?;
        Some(StartupDeclaration::new(
            facts
                .provider
                .as_deref()
                .ok_or("rb-node: resume requires configured declaration")?,
            facts
                .model
                .as_deref()
                .ok_or("rb-node: resume requires configured declaration")?,
            facts
                .harness
                .as_deref()
                .ok_or("rb-node: resume requires configured declaration")?,
            facts
                .config
                .as_ref()
                .ok_or("rb-node: resume requires configured declaration")?,
        )?)
    } else {
        None
    };

    // Enrollment (`.1.2.1`): when a token is provided, consume it BEFORE any
    // channel traffic. The token is the credential, and the CHANNEL identity is
    // the workload certificate issued by the response (`.1.2.2`); a version-6
    // enrolment carries no secret (`PHASE-8.6.4.5.2`).
    if let Some(token) = &args.enroll_token {
        let nonce = args
            .enroll_nonce
            .as_deref()
            .ok_or("rb-node: --enroll-token requires --enroll-nonce")?;
        let channel = NodeChannel::for_enrollment(&args.server, node_id.clone());
        let facts = mode.enrollment_facts(&args)?;
        let enroll_resp = channel
            .enroll_with_facts(
                token,
                node_id,
                &args.host_claim,
                nonce,
                facts.provider.as_deref(),
                facts.model.as_deref(),
                facts.harness.as_deref(),
                facts.config.as_ref(),
            )
            .await
            .map_err(|e| format!("rb-node: enrollment failed: {e}"))?;
        // Persist the workload certificate beside the journal (`.1.2.1`,
        // ADR-007): the `.1.2.2` handshake signs its proof with this key.
        save_workload_identity(&args.journal, &enroll_resp)
            .map_err(|e| format!("rb-node: could not store the workload certificate: {e}"))?;
        eprintln!(
            "rb-node: {} enrolled on host claim `{}` (cert fingerprint {})",
            node_id,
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

    let node = Node::open(&args.journal, &args.server, node_id.clone(), cert_der, key).await?;
    // Preserve a resumable local journal beside any issued identity before
    // refusing settings changed during enrollment. No reconcile or Worker has
    // started; explicit resume can restore the original declaration and source.
    if args.guest_context_task_config.is_some() {
        mode.check_startup_source()?;
    }
    node.reconcile().await?;
    eprintln!("rb-node: {node_id} reconciled with {}", args.server);

    if let Some(declaration) = &startup_declaration {
        let kind = declaration_kind.expect("declaration is constructed for explicit startup");
        mode.check_startup_source()?;
        let check = node
            .channel()
            .check_startup_declaration(declaration)
            .await
            .map_err(|e| format!("rb-node: {kind} startup declaration check failed: {e}"))?;
        mode.check_startup_source()?;
        if !check.matched() {
            return Err(
                format!("rb-node: {kind} startup declaration differs from enrollment").into(),
            );
        }
        if resume_kind.is_some() {
            eprintln!("rb-node: existing {kind} startup declaration matched");
        } else {
            eprintln!("rb-node: configured {kind} startup declaration matched");
        }
    }

    let local = LocalBudget::new(ceiling);
    let poll = Duration::from_millis(args.poll_ms);
    let heartbeat = Duration::from_millis(args.heartbeat_ms);
    match mode {
        SelectedMode::Fake(adapter) => {
            let worker = Worker::new(node.clone(), adapter, local, poll);
            run_worker(node, worker, heartbeat, poll, false).await
        }
        #[cfg(unix)]
        SelectedMode::Mailbox { adapter, settings } => {
            let worker = Worker::new_mailbox(node.clone(), adapter, local, poll, *settings);
            run_worker(node, worker, heartbeat, poll, false).await
        }
        #[cfg(unix)]
        SelectedMode::Task {
            config,
            source: _source,
        } => {
            let worker = Worker::<GuestTaskAdapter>::new_guest_task(
                node.clone(),
                config,
                std::sync::Arc::new(local),
                poll,
            )?;
            run_worker(node, worker, heartbeat, poll, false).await
        }
        #[cfg(unix)]
        SelectedMode::ContextTask { settings } => {
            settings.check_source().map_err(|error| {
                format!("rb-node: context task startup source changed: {error}")
            })?;
            let worker = Worker::<GuestTaskAdapter>::new_guest_context_task(
                node.clone(),
                settings.config().clone(),
                std::sync::Arc::new(local),
                poll,
            )?;
            run_worker(node, worker, heartbeat, poll, true).await
        }
    }
}

// Fixed operator signals only; this is stop intent, never cleanup proof.
async fn context_shutdown_signal() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut interrupt = signal(SignalKind::interrupt())?;
        let mut terminate = signal(SignalKind::terminate())?;
        eprintln!("rb-node: context worker ready; interrupt or terminate to drain");
        tokio::select! {
            signal = interrupt.recv() => signal,
            signal = terminate.recv() => signal,
        }
        .ok_or_else(|| std::io::Error::other("context shutdown signal source closed"))
    }
    #[cfg(not(unix))]
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "context shutdown signals require Unix",
    ))
}

async fn ordinary_shutdown_signal() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut interrupt = signal(SignalKind::interrupt())?;
        let mut terminate = signal(SignalKind::terminate())?;
        eprintln!("rb-node: ordinary worker ready; interrupt or terminate to drain");
        tokio::select! {
            signal = interrupt.recv() => signal,
            signal = terminate.recv() => signal,
        }
        .ok_or_else(|| std::io::Error::other("ordinary shutdown signal source closed"))
    }
    #[cfg(not(unix))]
    {
        eprintln!("rb-node: ordinary worker ready; interrupt to drain");
        tokio::signal::ctrl_c().await
    }
}

async fn run_worker<A: Adapter>(
    node: Node,
    worker: Worker<A>,
    heartbeat: Duration,
    poll: Duration,
    graceful_context_shutdown: bool,
) -> Result<(), Error> {
    // The lease heartbeat (`.1.2.2`): keep the server-side lease alive while the
    // process runs. A refused heartbeat (fenced by a newer handshake, or expired)
    // only logs: the worker's poll fails on the same condition and the main loop's
    // reconcile re-handshakes — the shared channel picks the fresh token up.
    let heartbeat_channel = node.channel().clone();
    let heartbeat_job = tokio::spawn(async move {
        loop {
            if let Err(e) = heartbeat_channel.heartbeat().await {
                eprintln!("rb-node: heartbeat refused ({e}) — awaiting re-handshake");
            }
            tokio::time::sleep(heartbeat).await;
        }
    });

    // Poll fixed signal registration before context work can create a job.
    // The canceled observation borrows Worker; its actual registry stays here.
    let result: Result<(), Error> = if graceful_context_shutdown {
        tokio::select! {
            biased;
            signal = context_shutdown_signal() => {
                match signal {
                    Ok(()) => {
                        eprintln!("rb-node: context shutdown requested; draining original worker");
                        Ok(())
                    }
                    Err(error) => Err(format!("rb-node: context shutdown signal failed: {error}").into()),
                }
            }
            result = work_loop(&node, &worker) => result,
        }
    } else {
        let (stop, mut stopping) = tokio::sync::watch::channel(false);
        let work = ordinary_work_loop(&node, &worker, poll, &mut stopping);
        tokio::pin!(work);
        tokio::select! {
            biased;
            signal = ordinary_shutdown_signal() => {
                eprintln!("rb-node: ordinary shutdown requested; draining current tick");
                stop.send_replace(true);
                // The tick may borrow an actual adapter attempt. Keep polling
                // this same future; a signal does not prove it is safe to drop.
                match work.await {
                    Err(error) => Err(error),
                    Ok(()) => signal.map_err(|error| {
                        format!("rb-node: ordinary shutdown signal failed: {error}").into()
                    }),
                }
            }
            result = &mut work => result,
        }
    };
    heartbeat_job.abort();
    let _ = heartbeat_job.await;
    // Returning a fatal error must pass through the actual registry's owning
    // Drop joins. process::exit would bypass those joins and strand children.
    drop(worker);
    if graceful_context_shutdown && result.is_ok() {
        eprintln!("rb-node: context shutdown complete; original worker drained");
    } else if result.is_ok() {
        eprintln!("rb-node: ordinary shutdown complete; original worker drained");
    }
    result
}

// Ordinary adapter execution belongs to the borrowed tick. Stop scheduling
// after the current tick/reconcile; never turn stop intent into cancellation
// evidence or discard the original fatal error returned while draining.
async fn ordinary_work_loop<A: Adapter>(
    node: &Node,
    worker: &Worker<A>,
    poll: Duration,
    stopping: &mut tokio::sync::watch::Receiver<bool>,
) -> Result<(), Error> {
    loop {
        if *stopping.borrow() {
            return Ok(());
        }
        let reason = match worker.tick().await {
            Ok(()) => {
                tokio::select! {
                    biased;
                    _ = stopping.changed() => return Ok(()),
                    _ = tokio::time::sleep(poll) => {}
                }
                continue;
            }
            Err(error) if error.calls_for_reconcile() => error.to_string(),
            Err(error) => {
                return Err(format!("rb-node: fatal worker error: {error}").into());
            }
        };
        if *stopping.borrow() {
            return Ok(());
        }
        eprintln!("rb-node: {reason} — reconciling");
        let mut failures = 0u32;
        loop {
            if *stopping.borrow() {
                return Ok(());
            }
            match node.reconcile().await {
                Ok(()) => break,
                Err(error) => {
                    let wait = reconcile_backoff(failures);
                    failures = failures.saturating_add(1);
                    eprintln!("rb-node: reconcile failed ({error}) — retrying in {wait:?}");
                    tokio::select! {
                        biased;
                        _ = stopping.changed() => return Ok(()),
                        _ = tokio::time::sleep(wait) => {}
                    }
                }
            }
        }
        eprintln!("rb-node: reconciled");
    }
}

async fn work_loop<A: Adapter>(node: &Node, worker: &Worker<A>) -> Result<(), Error> {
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
                return Err(format!("rb-node: fatal worker error: {e}").into());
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

/// Persist the workload certificate beside the journal (`PHASE-2.1.2.1`,
/// ADR-007): `cert.der` + `key.der` in the journal's directory. The files are
/// node-local state (the journal's own volume — §13); the `.1.2.2` handshake
/// loads them to sign its proof.
fn save_workload_identity(
    journal_path: &std::path::Path,
    enroll: &serde_json::Value,
) -> Result<(), String> {
    let cert = enroll
        .get("cert_der")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "the enroll response lacks cert_der".to_string())?;
    let key = enroll
        .get("key_der")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "the enroll response lacks key_der".to_string())?;
    // Validate both wire fields before publishing either file.
    let cert = decode_identity_hex(cert)?;
    let key = decode_identity_hex(key)?;
    persist_workload_identity(journal_path, &cert, &key).map_err(|e| e.to_string())
}
