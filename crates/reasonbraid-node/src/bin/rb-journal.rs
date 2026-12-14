//! `rb-journal` — the ReasonBraid node journal inspection CLI (`PHASE-0.3.1`).
//!
//! Operators inspect a node journal without opening SQLite by hand (`KICKOFF.md` WP3
//! acceptance). The handle is opened READ-ONLY (`SQLITE_OPEN_READONLY`), so this tool
//! can never mutate the journal — and WAL mode lets it run beside a live node.
//!
//! - `inspect`   — durability profile, integrity check, schema version, row counts.
//! - `pending`   — in-flight attempts (prepared/dispatched) and events awaiting ack.
//! - `ambiguous` — `outcome_unknown` attempts awaiting proof or adjudication, with
//!   their before/after boundary history.
//! - `attempt`   — one provider attempt in any state with its boundary history.
//! - `command`   — one received command's original receipt and local operation.
//! - `operation` — one local operation and its recorded provider attempts.
//! - `events`    — every event the node emitted (original ids + payloads), the
//!   duplicate-transport evidence surface (`PHASE-0.6.2`).

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use reasonbraid_node::{AttemptInspection, Journal, JournalError};

#[derive(Parser)]
#[command(
    name = "rb-journal",
    version = env!("CARGO_PKG_VERSION"),
    about = "ReasonBraid node journal inspection (read-only by construction)"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Journal health: durability profile, integrity check, schema version, row counts.
    Inspect {
        /// Path to the node journal file (e.g. `<node-dir>/node.db`).
        path: PathBuf,
        /// Emit machine-readable JSON instead of the human-readable summary.
        #[arg(long)]
        json: bool,
    },
    /// In-flight work: attempts not yet terminal and outgoing events not yet acknowledged.
    Pending {
        /// Path to the node journal file.
        path: PathBuf,
        /// Emit machine-readable JSON instead of the human-readable listing.
        #[arg(long)]
        json: bool,
    },
    /// Ambiguous provider attempts (outcome_unknown) awaiting proof or adjudication.
    Ambiguous {
        /// Path to the node journal file.
        path: PathBuf,
        /// Emit machine-readable JSON instead of the human-readable listing.
        #[arg(long)]
        json: bool,
    },
    /// One provider attempt, including its terminal state and recorded evidence.
    Attempt {
        /// Path to the node journal file.
        path: PathBuf,
        /// The attempt to read.
        #[arg(long)]
        attempt_id: String,
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// One received command's original receipt and associated local operation.
    Command {
        /// Path to the node journal file.
        path: PathBuf,
        /// The command to read.
        #[arg(long)]
        command_id: String,
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// One local operation and its recorded provider attempts.
    Operation {
        /// Path to the node journal file.
        path: PathBuf,
        /// The local operation to read.
        #[arg(long)]
        operation_id: String,
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Every event the node emitted (acknowledged or not), with its original ids —
    /// the duplicate-transport evidence surface (`PHASE-0.6.2`).
    Events {
        /// Path to the node journal file.
        path: PathBuf,
        /// Emit machine-readable JSON instead of the human-readable listing.
        #[arg(long)]
        json: bool,
        /// Read one event by its original ID.
        #[arg(long)]
        event_id: Option<String>,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), JournalError> {
    match cli.command {
        Cmd::Inspect { path, json } => inspect(&path, json).await,
        Cmd::Pending { path, json } => pending(&path, json).await,
        Cmd::Ambiguous { path, json } => ambiguous(&path, json).await,
        Cmd::Attempt {
            path,
            attempt_id,
            json,
        } => attempt(&path, &attempt_id, json).await,
        Cmd::Command {
            path,
            command_id,
            json,
        } => command(&path, &command_id, json).await,
        Cmd::Operation {
            path,
            operation_id,
            json,
        } => operation(&path, &operation_id, json).await,
        Cmd::Events {
            path,
            json,
            event_id,
        } => events(&path, json, event_id.as_deref()).await,
    }
}

async fn inspect(path: &PathBuf, json: bool) -> Result<(), JournalError> {
    let journal = Journal::open_readonly(path).await?;
    let health = journal.health().await?;
    let counts = journal.counts().await?;

    if json {
        println!(
            "{}",
            serde_json::json!({
                "journal": journal.path().to_string_lossy(),
                "health": health,
                "counts": {
                    "commands": counts.commands,
                    "operations": counts.operations,
                    "attempts_prepared": counts.attempts_prepared,
                    "attempts_dispatched": counts.attempts_dispatched,
                    "attempts_completed": counts.attempts_completed,
                    "attempts_failed_before_dispatch": counts.attempts_failed_before_dispatch,
                    "attempts_failed_known": counts.attempts_failed_known,
                    "attempts_outcome_unknown": counts.attempts_outcome_unknown,
                    "attempts_reconciled": counts.attempts_reconciled,
                    "events_emitted": counts.events_emitted,
                    "events_acked": counts.events_acked,
                },
            })
        );
        return Ok(());
    }

    println!("journal: {}", journal.path().display());
    println!("journal_mode: {} (recorded profile)", health.journal_mode);
    println!("synchronous: {} (recorded profile)", health.synchronous);
    println!("foreign_keys: {}", health.foreign_keys);
    println!("busy_timeout_ms: {}", health.busy_timeout_ms);
    println!("schema user_version: {}", health.user_version);
    println!("quick_check: {}", health.quick_check);
    println!(
        "commands: {} · operations: {}",
        counts.commands, counts.operations
    );
    println!(
        "attempts: prepared={} dispatched={} completed={} failed_before_dispatch={} \
         failed_known={} outcome_unknown={} reconciled={}",
        counts.attempts_prepared,
        counts.attempts_dispatched,
        counts.attempts_completed,
        counts.attempts_failed_before_dispatch,
        counts.attempts_failed_known,
        counts.attempts_outcome_unknown,
        counts.attempts_reconciled
    );
    println!(
        "outgoing events: emitted={} acked={}",
        counts.events_emitted, counts.events_acked
    );
    Ok(())
}

async fn pending(path: &PathBuf, json: bool) -> Result<(), JournalError> {
    let journal = Journal::open_readonly(path).await?;
    let attempts = journal.pending_attempts().await?;
    let events = journal.pending_events().await?;

    if json {
        println!(
            "{}",
            serde_json::json!({ "attempts": attempts, "events": events })
        );
        return Ok(());
    }

    println!("pending attempts: {}", attempts.len());
    for a in &attempts {
        match &a.provider_request_id {
            Some(provider) => println!(
                "  {}  {}  op {}  provider_request_id={}",
                a.attempt_id, a.status, a.operation_id, provider
            ),
            None => println!("  {}  {}  op {}", a.attempt_id, a.status, a.operation_id),
        }
    }
    println!(
        "pending outgoing events (awaiting acknowledgement): {}",
        events.len()
    );
    for e in &events {
        println!(
            "  {}  op {}  emitted_at={}",
            e.event_id, e.operation_id, e.emitted_at
        );
    }
    Ok(())
}

async fn events(path: &PathBuf, json: bool, event_id: Option<&str>) -> Result<(), JournalError> {
    let journal = Journal::open_readonly(path).await?;
    let emitted = match event_id {
        Some(id) => vec![journal.outgoing_event(id).await?],
        None => journal.emitted_events().await?,
    };

    if json {
        println!("{}", serde_json::json!({ "events": emitted }));
        return Ok(());
    }

    println!("emitted events: {}", emitted.len());
    for e in &emitted {
        println!(
            "  {}  op {}  emitted_at={}  payload={}",
            e.event_id, e.operation_id, e.emitted_at, e.payload
        );
    }
    Ok(())
}

async fn ambiguous(path: &PathBuf, json: bool) -> Result<(), JournalError> {
    let journal = Journal::open_readonly(path).await?;
    let attempts = journal.inspect_ambiguous_attempts().await?;

    if json {
        println!("{}", serde_json::json!({ "attempts": attempts }));
        return Ok(());
    }

    println!("ambiguous attempts: {}", attempts.len());
    for inspection in &attempts {
        print_attempt(inspection);
    }
    Ok(())
}

async fn attempt(path: &PathBuf, attempt_id: &str, json: bool) -> Result<(), JournalError> {
    let journal = Journal::open_readonly(path).await?;
    let inspection = journal.inspect_attempt(attempt_id).await?;

    if json {
        println!("{}", serde_json::json!(inspection));
    } else {
        println!("attempt:");
        print_attempt(&inspection);
    }
    Ok(())
}

async fn command(path: &PathBuf, command_id: &str, json: bool) -> Result<(), JournalError> {
    let journal = Journal::open_readonly(path).await?;
    let receipt = journal.inspect_command(command_id).await?;
    if json {
        println!("{}", serde_json::json!(receipt));
        return Ok(());
    }
    println!("command: {}", receipt.command_id);
    println!("tenant: {}", receipt.tenant_id);
    println!("thread: {}", receipt.thread_id);
    println!("received_at: {}", receipt.received_at);
    println!("server_cursor: {}", receipt.server_cursor);
    println!(
        "operation: {}",
        receipt.operation_id.as_deref().unwrap_or("unrecorded")
    );
    Ok(())
}

async fn operation(path: &PathBuf, operation_id: &str, json: bool) -> Result<(), JournalError> {
    let journal = Journal::open_readonly(path).await?;
    let inspection = journal.inspect_operation(operation_id).await?;
    if json {
        println!("{}", serde_json::json!(inspection));
        return Ok(());
    }
    println!("operation: {}", inspection.operation_id);
    println!("command: {}", inspection.command_id);
    println!("created_at: {}", inspection.created_at);
    println!("attempts: {}", inspection.attempts.len());
    for attempt in &inspection.attempts {
        println!(
            "  {}  {}  updated_at={}",
            attempt.attempt_id, attempt.status, attempt.updated_at
        );
    }
    Ok(())
}

fn print_attempt(inspection: &AttemptInspection) {
    let attempt = &inspection.attempt;
    println!(
        "  {}  {}  op {}  updated_at={}",
        attempt.attempt_id, attempt.status, attempt.operation_id, attempt.updated_at
    );
    if let Some(provider) = &attempt.provider_request_id {
        println!("    provider_request_id={provider}");
    }
    if let Some(evidence) = &attempt.evidence {
        println!("    evidence={evidence}");
    }
    for transition in &inspection.transitions {
        println!(
            "    {} -> {}  (at {})",
            transition.from_status, transition.to_status, transition.at
        );
    }
}
