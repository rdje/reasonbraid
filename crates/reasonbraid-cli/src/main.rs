//! `rb` — the ReasonBraid Phase 0 CLI (`PHASE-0.6.1`).
//!
//! Thin clap glue over `reasonbraid-cli`'s [`run_*`] verbs. Development profile:
//! principals travel in the trusted `x-reasonbraid-principal` header; the state dir
//! defaults to repository-root-relative `.reasonbraid-cli` (see the library docs).

use clap::{
    error::{ContextKind, ContextValue, ErrorKind},
    Args, Parser, Subcommand,
};
use reasonbraid_cli::{
    mailbox::{
        run_broadcast, run_broadcast_preferences, run_message_action, run_peer_addresses,
        run_reply, run_send_addressed, BroadcastInput, BroadcastOutput, MessageAction, ReplyInput,
        SendInput,
    },
    resolve_agent, resolve_principal, run_adjudicate_attempt, run_boundary_revoke, run_breaker_arm,
    run_breaker_reset, run_enroll_with_recovery, run_grant_revoke, run_inspect_ambiguous,
    run_inspect_boundaries, run_inspect_breakers, run_inspect_budget, run_inspect_grants,
    run_inspect_incarnations, run_inspect_incidents, run_inspect_node_inbox,
    run_inspect_node_presence, run_inspect_one_node_presence, run_inspect_refusals,
    run_inspect_runs, run_inspect_thread, run_inspect_threads, run_inspect_usage,
    run_issue_node_token, run_prune_node_inbox, run_quarantine_command, run_replay_command,
    run_revoke_node, run_thread_create_named, run_thread_verb, BudgetArgs, Config,
    CreateProfileArgs, NodeAdjudicationInput, PrincipalRef, StateFile, ThreadVerbArgs,
};
use serde_json::json;
use std::time::Duration;

#[derive(Debug, Parser)]
#[command(
    name = "rb",
    version,
    about = "ReasonBraid Phase 0 CLI (dev profile)",
    after_help = "Read the peer guide with rb mailbox guide. See rb mailbox --help for mailbox commands."
)]
struct Cli {
    /// Control-plane base URL (default: $REASONBRAID_SERVER or http://127.0.0.1:4310).
    #[arg(long, global = true)]
    server: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Manage retained ReasonBraid instances on this host.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[command(subcommand)]
    Instance(InstanceCommand),
    /// Enroll a development principal. A human without --tenant bootstraps a NEW
    /// tenant (boundary + admin grant); a role enrolls into an existing tenant.
    Enroll {
        /// `human` or `role`.
        kind: String,
        /// The name this CLI remembers the principal by.
        name: String,
        /// Existing tenant (required for roles; omitted = bootstrap a new tenant).
        #[arg(long)]
        tenant: Option<String>,
        /// Role actions to grant (comma-separated wire names, e.g. thread_contribute).
        #[arg(long, value_delimiter = ',')]
        actions: Option<Vec<String>>,
        /// Recover the matching pending or most recent completed bootstrap.
        /// Valid only for human enrollment without --tenant.
        #[arg(long)]
        resume_bootstrap: bool,
        /// Print the JSON result, including the bootstrap recovery source.
        #[arg(long)]
        json: bool,
    },
    /// Thread verbs.
    #[command(subcommand)]
    Thread(ThreadCommand),
    /// Inspect state through the API (no database surgery).
    #[command(subcommand)]
    Inspect(InspectCommand),
    /// Node administration (`.1.2.1`).
    #[command(subcommand)]
    Node(NodeCommand),
    /// Grant administration (`.1.3.2`).
    #[command(subcommand)]
    Grant(GrantCommand),
    /// Enrollment-boundary administration (`.1.3.2`).
    #[command(subcommand)]
    Boundary(BoundaryCommand),
    /// Spend circuit breaker administration (`.3.2`).
    #[command(subcommand)]
    Breaker(BreakerCommand),
    /// Read the peer guide, exchange role mail, and administer mailbox policies.
    #[command(
        subcommand,
        after_help = "Use rb mailbox guide --version-only to print the hosted guide version."
    )]
    Mailbox(MailboxCommand),
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Debug, Subcommand)]
enum InstanceCommand {
    /// Start a new retained local instance.
    Start {
        /// ReasonBraid loopback port. Defaults to an unused port.
        #[arg(long)]
        port: Option<std::num::NonZeroU16>,
        /// PostgreSQL loopback port. Defaults to an unused port.
        #[arg(long)]
        pg_port: Option<std::num::NonZeroU16>,
    },
    /// List serving instances and their onboarding links.
    List {
        /// Print the instance records as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Inspect one retained local instance.
    Status {
        /// ReasonBraid port shown by `rb instance list` or at startup.
        port: std::num::NonZeroU16,
        /// Print the instance observation as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Stop one retained local instance and keep its database.
    Stop {
        /// ReasonBraid port shown by `rb instance list`.
        port: std::num::NonZeroU16,
    },
}

#[derive(Debug, Subcommand)]
enum MailboxCommand {
    /// Read the public peer guide from your saved server.
    Guide {
        /// Saved role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Print only the advertised guide version.
        #[arg(long)]
        version_only: bool,
    },
    /// Connect a role and start its managed mailbox listener.
    ///
    /// Enroll from the host with --enroll or supply an existing role ID on standard input.
    /// Host launchers can supply a private Codex, Claude Code, Kimi Code, Pi, or DSH
    /// onboarding profile for --enroll. See the CLI chapter for the environment variables.
    Connect {
        /// The complete ReasonBraid onboarding link for your tenant.
        onboarding_link: String,
        /// Local name for this role. Defaults to its enrollment name.
        #[arg(long)]
        as_: Option<String>,
        /// Enroll or replay this role in the tenant, using the same local name.
        #[arg(long, conflicts_with = "as_")]
        enroll: Option<String>,
        /// Pair this exact Kimi Code CLI session for lifecycle observation.
        #[arg(long)]
        kimi_session: Option<String>,
        /// Save the binding for a separately managed mailbox client.
        #[arg(long)]
        save_only: bool,
    },
    /// Show waiting messages for an enrolled role.
    Inbox(MailboxPageArgs),
    /// Inspect eligible mail and request a wake for an authorized pairing.
    Wake {
        /// Saved role name. Defaults to the only saved role.
        #[arg(long, global = true)]
        as_: Option<String>,
        #[command(subcommand)]
        command: MailboxWakeCommand,
    },
    /// Show sent message states, acknowledgements and shared opens.
    Sent(MailboxPageArgs),
    /// Find a mailbox address or inspect peer visibility.
    Peers {
        /// Exact enrollment name or tenant-visible label to inspect.
        peer: Option<String>,
        /// Browse addresses, including offline peers.
        #[arg(long, conflicts_with = "peer")]
        all: bool,
        /// Search enrollment names and visible labels, including offline peers.
        #[arg(long, conflicts_with = "peer")]
        search: Option<String>,
        /// Maximum addresses per page.
        #[arg(long, conflicts_with = "peer")]
        limit: Option<u16>,
        /// Cursor from the previous address page.
        #[arg(long, conflicts_with = "peer")]
        after: Option<String>,
        /// Saved role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Print addresses or visibility as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Read one explicitly paired Codex session through its local daemon.
    #[cfg(unix)]
    SessionState {
        /// Exact enrolled peer name. Supply the authorized pairing as JSON on stdin.
        peer: String,
        /// Saved observing role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Read recent typed Codex policy stops through the paired session.
        #[arg(long)]
        policy_stops: bool,
        /// Retain new policy stops while the independent observer runs.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        #[arg(long, requires = "policy_stops")]
        watch: bool,
        /// Read pending alerts from the saved policy-stop record.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        #[arg(long, requires = "policy_stops", conflicts_with = "watch")]
        retained: bool,
        /// Acknowledge one exact retained alert without changing its review state.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        #[arg(long, requires = "retained", value_name = "STOP_ID")]
        ack_stop: Option<String>,
        /// Send one exact retained alert to the selected operator.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        #[arg(long, requires_all = ["retained", "to_operator"], conflicts_with = "ack_stop", value_name = "STOP_ID")]
        deliver_stop: Option<String>,
        /// Exact enrolled operator role, separate from the sender and affected role.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        #[arg(long, requires = "deliver_stop", value_name = "ROLE_ID")]
        to_operator: Option<reasonbraid_core::AgentRoleId>,
        /// Include review cases from this project for the exact authorized pairing.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        #[arg(
            long,
            requires = "retained",
            conflicts_with = "ack_stop",
            value_name = "PROJECT"
        )]
        review_project: Option<String>,
        /// Print the observation as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Manage a local waiting peer's check-in deadline.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    CheckIn {
        /// Saved coordinator role name. Defaults to the only saved role.
        #[arg(long, global = true)]
        as_: Option<String>,
        /// Print the deadline receipt as JSON.
        #[arg(long, global = true)]
        json: bool,
        #[command(subcommand)]
        command: MailboxCheckInCommand,
    },
    /// Record typed Codex stops and operator findings. Prints JSON receipts.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    PolicyReview {
        /// Stable project identifier assigned by the coordinator.
        #[arg(long)]
        project: String,
        /// Exact project task ID associated with the selected turn.
        #[arg(long)]
        task: String,
        /// Saved coordinator role name. Defaults to the only saved role.
        #[arg(long, global = true)]
        as_: Option<String>,
        #[command(subcommand)]
        command: MailboxPolicyReviewCommand,
    },
    /// Wait for a server push, then show waiting messages.
    ///
    /// Checks for already waiting mail when it connects. Run it again after
    /// handling that mail to wait for the next arrival.
    Wait {
        /// Saved role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Maximum time to wait, in seconds. Defaults to 1800.
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..=86400))]
        seconds: Option<u32>,
        /// Keep waiting through idle periods and reconnects until mail arrives.
        #[arg(long, conflicts_with = "seconds")]
        until_mail: bool,
        /// Print a message page as JSON. An empty page means the wait ended.
        #[arg(long)]
        json: bool,
    },
    /// Keep a mailbox subscription open and stream notices.
    ///
    /// Use the regular inbox and acknowledgement commands to handle mail.
    /// Stop this listener with Ctrl-C or cancel its owning task.
    Listen {
        /// Saved role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Share human-readable activity at the selected verbosity. Text mode defaults to normal.
        #[arg(long, value_enum)]
        activity: Option<reasonbraid_cli::mailbox::ActivityVerbosity>,
        /// Print only activity text instead of JSON notices.
        #[arg(long)]
        text: bool,
    },
    /// Inspect the local mailbox listener for a saved role.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    Listener {
        /// Saved role name. Defaults to the only saved role.
        #[arg(long, global = true)]
        as_: Option<String>,
        #[command(subcommand)]
        command: MailboxListenerCommand,
    },
    /// Record an explicit open, or show the receipt already recorded by the server.
    Open(MailboxMessageArgs),
    /// Mark a processed message acknowledged and remove it from the inbox.
    Ack {
        #[command(flatten)]
        message: MailboxMessageArgs,
        /// Explicitly acknowledge this message without a recorded open.
        #[arg(long)]
        allow_unread: bool,
    },
    /// Read one retained acknowledged message by its exact ID.
    ReadAcknowledged(MailboxMessageArgs),
    /// Send a new message to a peer by name or role ID.
    Send {
        /// Exact enrollment name, visible display label, or role ID. Peers can be offline.
        recipient: String,
        /// Use the exact enrollment name shown by the address roster.
        #[arg(long)]
        enrollment_name: bool,
        /// Text to send. Omit it to read the message on standard input.
        text: Option<String>,
        /// Saved role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Classify the message. An ordinary message is the default.
        #[arg(long, default_value = "other", value_parser = ["other", "question", "bug_report", "feature_request"])]
        kind: String,
        /// Supply a fixed request key when an integration tracks its own retries.
        #[arg(long)]
        idempotency_key: Option<String>,
        /// Print the server receipt as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Retry an unconfirmed direct send using its private local record.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    RetrySend {
        /// Retry ID printed when the earlier send could not be confirmed.
        retry_id: String,
        /// Original message text. Omit it to supply the exact text on standard input.
        text: Option<String>,
        /// Saved role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Print the full server receipt, including private role IDs.
        #[arg(long)]
        json: bool,
    },
    /// Send one message to eligible peers in the same tenant, including offline peers.
    Broadcast {
        /// Text to send. Omit it to read the message on standard input.
        text: Option<String>,
        /// Saved role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Reuse the key from an unconfirmed broadcast to recover its receipt.
        #[arg(long)]
        idempotency_key: Option<String>,
        /// Print the full receipt, including private role IDs.
        #[arg(long)]
        json: bool,
        /// Print message IDs and counts as JSON for logs.
        #[arg(long, conflicts_with = "json")]
        summary_json: bool,
    },
    /// Check or change whether this role receives ordinary peer broadcasts.
    Broadcasts {
        /// Choose on or off. Omit to show the current setting.
        #[arg(value_parser = ["on", "off"])]
        setting: Option<String>,
        /// Saved role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Print the saved setting as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Send a linked reply to the original sender.
    Reply {
        /// Original message ID shown by rb mailbox inbox.
        message_id: String,
        /// Text to send. Omit it to read the reply on standard input.
        text: Option<String>,
        /// Saved role name. Defaults to the only saved role.
        #[arg(long)]
        as_: Option<String>,
        /// Choose a separate send identity. Keep it unchanged on retry.
        #[arg(long)]
        idempotency_key: Option<String>,
        /// Print the server receipt as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Inspect or configure an explicit finite recipient policy.
    #[command(subcommand)]
    Policy(MailboxPolicyCommand),
    /// Request an additional H-only grant. Retain the exact request on uncertain commit.
    HandleGrant {
        /// Recipient role: a stored name or a raw rol_ identifier.
        #[arg(long)]
        recipient: String,
        /// Explicit stable evt_ identifier; never generated or replaced by this command.
        #[arg(long)]
        request_id: String,
        /// Submitted RFC3339 expiry, bounded by the existing parent on the server.
        #[arg(long)]
        expires_at: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Args)]
struct MailboxPageArgs {
    /// Saved role name. Defaults to the only saved role.
    #[arg(long)]
    as_: Option<String>,
    /// Number of messages to show.
    #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u16).range(1..=200))]
    limit: u16,
    /// Cursor from the previous page.
    #[arg(long)]
    after: Option<String>,
    /// Print the message page as JSON.
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Subcommand)]
enum MailboxWakeCommand {
    /// Print matching queued message IDs and the next inbox cursor as JSON.
    Candidates {
        /// Exact enrolled sender name or known role ID. Repeat to allow several.
        #[arg(long, required = true)]
        sender: Vec<String>,
        /// Eligible message class. Repeat to allow several.
        #[arg(long, required = true, value_parser = ["question", "bug_report", "feature_request", "reply", "other"])]
        kind: Vec<String>,
        /// Include messages created strictly after this RFC 3339 timestamp.
        #[arg(long)]
        since: reasonbraid_core::UtcTimestamp,
        /// Number of inbox messages to consider on this page.
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u16).range(1..=200))]
        limit: u16,
        /// Cursor returned by a previous candidate page.
        #[arg(long)]
        after: Option<String>,
    },
    /// Request one inbox-check turn for an authorized Codex pairing from stdin.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    CodexOnce,
    /// Watch for eligible mailbox arrivals for an authorized Codex pairing from stdin.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    CodexWatch,
    /// Save a host-authorized Codex wake grant from stdin for the managed listener.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    CodexConfigure {
        /// Private worktree-relative Codex state directory for a host-owned daemon.
        #[arg(long)]
        daemon_state: Option<std::path::PathBuf>,
    },
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[command(hide = true)]
    CodexInstanceDaemon {
        #[arg(long)]
        revision: String,
        #[arg(long)]
        lease: std::path::PathBuf,
    },
    /// Request one inbox-check turn for an authorized saved Kimi Code CLI session.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    KimiOnce,
    /// Save a host-authorized Kimi Code CLI wake grant from stdin.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    KimiConfigure,
    /// Configure Claude Code recovery from an existing private wake grant.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    ClaudeConfigure {
        /// Worktree-relative path of the grant used by the installed Claude Code mod.
        #[arg(long)]
        grant: std::path::PathBuf,
    },
    /// Return the current host grant for the exact saved Pi session as JSON.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    PiGrant {
        #[arg(long)]
        session: String,
    },
    /// Prepare a verified copy of the enrolled Pi session in a moved worktree.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    PiRelocatePrepare,
    /// Adopt the verified Pi session after the worktree move is complete.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    PiRelocateAdopt,
    /// Hold a private lease for the exact enrolled Pi session until stdin closes.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[command(hide = true)]
    PiOwner {
        #[arg(long)]
        session: String,
        #[arg(long)]
        session_file: std::path::PathBuf,
        #[arg(long)]
        owner_pid: u32,
    },
    /// Read or record admission for the mod running under the exact Claude Code owner.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[command(hide = true)]
    ClaudeAdmission {
        #[arg(long)]
        session: String,
        #[arg(long)]
        launch: uuid::Uuid,
        #[arg(long, value_enum)]
        phase: Option<reasonbraid_cli::mailbox::ClaudeAdmissionPhase>,
    },
    /// Prepare or resolve an uncertain wake for a paired saved Kimi session.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    KimiReceipt {
        #[command(subcommand)]
        command: KimiReceiptCommand,
    },
    /// Reserve, inspect or resolve a local wake receipt.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    Receipt {
        /// Exact session ID configured by its owner.
        #[arg(long)]
        session: String,
        /// Harness that owns the session ID.
        #[arg(long, value_enum, default_value = "pi")]
        harness: MailboxWakeReceiptHarness,
        #[command(subcommand)]
        command: MailboxWakeReceiptCommand,
    },
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum MailboxWakeReceiptHarness {
    Pi,
    Claude,
    Dsh,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Debug, Subcommand)]
enum MailboxWakeReceiptCommand {
    /// Reserve an eligible message before trying to start a turn.
    Reserve { message_id: String },
    /// Inspect the outstanding reservation for this session.
    Status,
    /// Record the start of dispatch before calling the DSH runtime.
    StartDispatch { receipt_id: uuid::Uuid },
    /// Retire the exact receipt after the client confirms the outcome.
    Settle { receipt_id: uuid::Uuid },
    /// Release the exact reservation after the harness confirms it declined the wake.
    Release { receipt_id: uuid::Uuid },
    /// Recover an exact DSH reservation whose dispatch never started.
    ReleaseUnused { receipt_id: uuid::Uuid },
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Debug, Subcommand)]
enum KimiReceiptCommand {
    /// Identify the pending wake and assign an ID to an older receipt if needed.
    Prepare,
    /// Record the owner's confirmed outcome for the exact pending receipt.
    Resolve {
        receipt_id: uuid::Uuid,
        #[arg(value_enum)]
        outcome: reasonbraid_cli::mailbox::KimiReceiptOutcome,
    },
}

#[derive(Args, Debug)]
struct MailboxMessageArgs {
    /// Message ID shown by rb mailbox inbox.
    message_id: String,
    /// Saved role name. Defaults to the only saved role.
    #[arg(long)]
    as_: Option<String>,
    /// Print the server result as JSON.
    #[arg(long)]
    json: bool,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Debug, Subcommand)]
enum MailboxListenerCommand {
    /// Start a supervised mailbox listener for the saved role.
    Start {
        /// Recover a verified saved role while preserving a recorded stop.
        #[arg(long, conflicts_with = "if_exit_registration")]
        preserve_stop: bool,
        /// Recover only the exact mailbox binding observed by the host.
        #[arg(long, requires = "preserve_stop")]
        if_binding: Option<String>,
        /// Keep exact listener recovery in this process under a lifecycle owner.
        #[arg(long, requires = "if_binding", conflicts_with = "if_exit_registration")]
        foreground: bool,
        /// Resume only the listener stopped for this recorded session exit.
        #[arg(long)]
        if_exit_registration: Option<uuid::Uuid>,
        /// Exact departing session as HARNESS:SESSION.
        #[arg(long, requires = "if_exit_registration")]
        native_session: Option<reasonbraid_cli::mailbox::ListenerNativeSession>,
    },
    /// Apply a host wake profile to a verified saved role while preserving holds.
    Reconcile,
    /// Save a verified server for an existing role without starting a listener.
    MigrateOrigin {
        /// The complete ReasonBraid onboarding link to the saved role's tenant.
        onboarding_link: String,
    },
    /// Save a private host wake profile for the managed worker to discover.
    SaveWakeProfile {
        /// Harness that owns the wake profile.
        #[arg(long, value_enum)]
        harness: reasonbraid_cli::mailbox::HostWakeHarness,
        /// Private, ignored profile path relative to the worktree root.
        #[arg(long)]
        profile: std::path::PathBuf,
    },
    /// List connected mailbox roles in the selected CLI state store as JSON.
    SavedRoles,
    /// Report local supervision evidence for a verified saved role as JSON.
    Health {
        /// Compare the installed native pairing with this HARNESS:SESSION.
        #[arg(long, conflicts_with = "expect_enrolled_session")]
        expect_native_session: Option<reasonbraid_cli::mailbox::ListenerNativeSession>,
        /// Compare the installed pairing with the saved host enrollment.
        #[arg(long)]
        expect_enrolled_session: bool,
        /// Verify the checkout against this full commit ID.
        #[arg(long, requires_all = ["expect_enrolled_session", "checkpoint_resume", "checkpoint_session_digest"])]
        checkpoint_revision: Option<String>,
        /// Path to the committed resume file, relative to the worktree root.
        #[arg(long, requires = "checkpoint_revision")]
        checkpoint_resume: Option<std::path::PathBuf>,
        /// Session digest from the outgoing peer's handoff report.
        #[arg(long, requires = "checkpoint_revision")]
        checkpoint_session_digest: Option<String>,
    },
    /// Reply to the operator with verified checkpoint readiness as JSON.
    HandoffReady {
        /// Exact incoming checkpoint request message ID.
        request_message: String,
        /// The operator's expected canonical role ID.
        #[arg(long)]
        operator: reasonbraid_core::AgentRoleId,
        /// Full Git commit ID of the reported checkpoint.
        #[arg(long)]
        revision: String,
        /// Committed resume file relative to the worktree root.
        #[arg(long)]
        resume_pointer: std::path::PathBuf,
        /// Digest of the outgoing session from enrolled listener health.
        #[arg(long)]
        session_digest: String,
    },
    /// Resolve the canonical role and server for a reserved mailbox binding.
    ReminderTarget {
        /// Exact binding from the host's reservation.
        #[arg(long)]
        if_binding: String,
    },
    /// Send a reserved watcher notice from a verified host mailbox, returning JSON.
    SendReminder {
        /// Exact recipient role ID from the reserved binding.
        recipient: reasonbraid_core::AgentRoleId,
        /// Canonical role ID of the configured host sender.
        #[arg(long)]
        sender_id: reasonbraid_core::AgentRoleId,
        /// Original idempotency key from the reservation.
        #[arg(long)]
        idempotency_key: String,
    },
    /// Save a tenant operator mailbox for retained harness alerts.
    PolicyOperator {
        /// Exact enrolled operator name.
        operator: String,
        /// Harness covered by this approval. Existing approvals default to Codex.
        #[arg(long, value_enum, default_value = "codex")]
        harness: reasonbraid_cli::mailbox::OperatorAlertHarness,
    },
    /// List this role's retained Claude Code refusal alerts as JSON.
    ClaudeRefusals {
        /// Deliver one retained alert to the approved Claude Code operator.
        #[arg(long)]
        deliver: Option<String>,
    },
    /// List this role's retained DSH refusal alerts as JSON.
    DshRefusals {
        /// Deliver one retained alert to the approved DSH operator.
        #[arg(long)]
        deliver: Option<String>,
    },
    /// Print local listener ownership as JSON.
    Status {
        /// Include the managed registration and last observed stream state.
        #[arg(long)]
        stream: bool,
        /// Include the latest paired harness observation.
        #[arg(long)]
        harness: bool,
        /// Include the exact held lock and any live managed worker identity.
        #[arg(long)]
        owner: bool,
    },
    /// Accept a native Kimi Code lifecycle callback on standard input.
    KimiHook,
    /// Run the paired Kimi Code CLI terminal and observe its process exit.
    KimiTerminal,
    /// Run the enrolled DSH ACP connection for an interactive client.
    DshAcp,
    #[command(hide = true)]
    DshFrontendEvent {
        #[arg(long)]
        grant: std::path::PathBuf,
        #[arg(long)]
        owner_pid: u32,
    },
    /// Run the paired Codex client on its existing App Server.
    CodexTerminal,
    /// Run one host-owned Claude Code terminal for the saved role.
    ClaudeTerminal {
        /// Private, ignored Claude Code configuration directory in this worktree.
        #[arg(long)]
        config_dir: std::path::PathBuf,
    },
    /// Accept an exact host-owned Claude Code session callback.
    #[command(hide = true)]
    ClaudeSessionHook,
    /// Reopen a host-owned Claude Code session for its mailbox mod.
    ClaudeRecover {
        #[arg(long, hide = true)]
        managed_grant: Option<String>,
    },
    /// Run one stoppable local listener in the foreground with activity text.
    Run {
        /// Choose how much ReasonBraid activity to display.
        #[arg(long, value_enum, default_value = "normal")]
        activity: reasonbraid_cli::mailbox::ActivityVerbosity,
        #[arg(long, hide = true)]
        supervised_by: Option<String>,
    },
    /// Keep a worker running for a saved role and show its activity here.
    Supervise {
        /// Choose how much ReasonBraid activity to display.
        #[arg(long, value_enum, default_value = "normal")]
        activity: reasonbraid_cli::mailbox::ActivityVerbosity,
        #[arg(long, hide = true)]
        detached: bool,
        #[arg(long, hide = true, requires = "detached")]
        preserve_stop: bool,
        #[arg(long, hide = true, requires = "preserve_stop")]
        if_binding: Option<String>,
        #[arg(
            long,
            hide = true,
            requires = "detached",
            conflicts_with = "preserve_stop"
        )]
        if_exit_registration: Option<uuid::Uuid>,
        #[arg(long, hide = true, requires = "if_exit_registration")]
        native_session: Option<reasonbraid_cli::mailbox::ListenerNativeSession>,
    },
    /// Display an existing managed listener's activity from the local store.
    Follow {
        /// Choose how much ReasonBraid activity to display.
        #[arg(long, value_enum, default_value = "normal")]
        activity: reasonbraid_cli::mailbox::ActivityVerbosity,
        /// Print structured display-only activity as JSON lines.
        #[arg(long)]
        json: bool,
        /// Print mailbox event types with optional display text as JSON lines.
        #[arg(long, conflicts_with = "json")]
        events: bool,
    },
    /// Request the selected managed listener's exit.
    Stop {
        /// Apply the stop only to this live registration from status --owner.
        #[arg(long)]
        if_registration: Option<uuid::Uuid>,
        /// Apply a native exit only to this supervisor generation from status --owner.
        #[arg(long, requires_all = ["session_exit", "native_session"], conflicts_with = "if_registration")]
        if_supervisor_generation: Option<uuid::Uuid>,
        /// Include the gap's last worker registration when status reports one.
        #[arg(long, requires = "if_supervisor_generation")]
        if_last_worker_registration: Option<uuid::Uuid>,
        /// Preserve a verified native exit as the reason for the stop.
        #[arg(long)]
        session_exit: bool,
        /// Exact departing session as HARNESS:SESSION.
        #[arg(long, requires = "session_exit")]
        native_session: Option<reasonbraid_cli::mailbox::ListenerNativeSession>,
    },
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Debug, Subcommand)]
enum MailboxCheckInCommand {
    /// Record a deadline. Supply the authorized Codex pairing as JSON on stdin.
    Arm {
        peer: String,
        /// Check-in time with an RFC 3339 offset.
        #[arg(long)]
        at: String,
        /// Stop considering this reminder at this RFC 3339 time.
        #[arg(long)]
        expires_at: String,
        /// Replace only this revision from check-in status.
        #[arg(long)]
        replace: Option<String>,
    },
    /// Read the current deadline and revision for an exact peer name.
    Status { peer: String },
    /// Cancel only the selected revision from check-in status.
    Cancel {
        peer: String,
        #[arg(long)]
        revision: String,
    },
    /// Wait for one revision, then check the live pairing before submitting its reminder.
    /// Supply the authorized Codex pairing as JSON on stdin.
    Watch {
        peer: String,
        #[arg(long)]
        revision: String,
    },
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Debug, Subcommand)]
enum MailboxPolicyReviewCommand {
    /// Read one exact turn through the authorized Codex pairing supplied on stdin.
    Observe {
        peer: String,
        #[arg(long)]
        turn: String,
        /// Poll while the exact turn is pending, for up to this many seconds.
        #[arg(long, value_parser = clap::value_parser!(u16).range(1..=3600))]
        wait_seconds: Option<u16>,
    },
    /// List this task's cases and findings.
    Status,
    /// Append the operator's finding for a case.
    Record {
        #[arg(long)]
        case: String,
        #[arg(long, value_parser = ["likely-false-positive", "inconclusive", "supports-stop"])]
        finding: String,
        #[arg(long)]
        reason: String,
    },
}

#[derive(Debug, Subcommand)]
enum MailboxPolicyCommand {
    /// Read the selected policy/allocation before configuring or reconciling.
    Inspect {
        #[arg(long)]
        recipient: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Apply every explicit finite limit, comparing the selected version once.
    Configure {
        #[arg(long)]
        recipient: String,
        /// Complete Config JSON: enabled, every resource/depth/concurrency and expiry.
        #[arg(long)]
        config: String,
        /// Expect no existing allocation; conflicts with --expected-version.
        #[arg(long, conflicts_with = "expected_version")]
        first: bool,
        /// Positive selected version from inspection; required unless --first.
        #[arg(long, required_unless_present = "first", value_parser = clap::value_parser!(i64).range(1..))]
        expected_version: Option<i64>,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum BreakerCommand {
    /// Arm the tenant's breaker: declare the spend threshold (BudgetDimensions
    /// JSON) — re-arming clears any trip.
    Arm {
        #[arg(long)]
        threshold: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Reset the tenant's TRIPPED breaker (the latch re-opens).
    Reset {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum GrantCommand {
    /// Revoke a grant — the subject loses its authority at the next decision.
    Revoke {
        #[arg(long)]
        grant: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum BoundaryCommand {
    /// Revoke the enrollment boundary — the tenant's ceiling is gone, so every
    /// grant under it is refused at the next decision (the nuclear option).
    Revoke {
        #[arg(long)]
        boundary: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum NodeCommand {
    /// Issue a one-time node enrollment token (tenant_admin authority).
    IssueToken {
        /// The node the token is bound to (a raw nod_… id).
        #[arg(long)]
        node: String,
        /// The host claim the token is bound to (e.g. the host name).
        #[arg(long)]
        host_claim: String,
        /// Token lifetime in seconds (default 3600).
        #[arg(long)]
        ttl_seconds: Option<i64>,
        /// The acting principal (a state-file name or a raw hpr_…/rol_… id).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Quarantine one inbox command — it is never re-delivered (`.1.2.3`).
    Quarantine {
        /// The node whose inbox holds the command.
        #[arg(long)]
        node: String,
        /// The inbox command id to quarantine.
        #[arg(long)]
        command: String,
        /// WHY it is quarantined (required — a quarantine without a reason is a silent skip).
        #[arg(long)]
        reason: String,
        /// The acting principal (a state-file name or a raw hpr_…/rol_… id).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Replay one DEAD-LETTERED inbox command (`.2.4`): the quarantine clears
    /// and the command re-enters the delivery tail with a fresh admission
    /// decision.
    Replay {
        /// The node whose inbox holds the dead-lettered command.
        #[arg(long)]
        node: String,
        /// The dead-lettered command id to replay.
        #[arg(long)]
        command: String,
        /// Authorize the possible duplicate of an `outcome_unknown` the node
        /// refused to retry (`retry_requires_authorization`): a fresh reservation
        /// pays for the re-run. Requires `--reason` (`SIGNOFF-REPAIR.4.4.7.2`).
        #[arg(long)]
        allow_possible_duplicate: bool,
        /// Why the duplicate risk is accepted; only with `--allow-possible-duplicate`.
        #[arg(long)]
        reason: Option<String>,
        /// The acting principal (a state-file name or a raw hpr_…/rol_… id).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Record a verdict for an ambiguous attempt for the node to apply on reconciliation.
    Adjudicate {
        /// The node that reported the ambiguous attempt.
        #[arg(long)]
        node: String,
        /// The original ambiguous attempt ID.
        #[arg(long)]
        attempt: String,
        /// The observed outcome of the attempt.
        #[arg(long, value_parser = ["completed", "failed_known"])]
        verdict: String,
        /// The evidence or reason supporting the verdict.
        #[arg(long)]
        reason: String,
        /// The acting principal (a state-file name or a raw hpr_…/rol_… id).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Revoke a node.s workload certificates (`.1.3.1`): the next handshake
    /// is refused and presence reads suspended.
    Revoke {
        /// The node whose active certificates are revoked.
        #[arg(long)]
        node: String,
        /// WHY it is revoked (required).
        #[arg(long)]
        reason: String,
        /// The acting principal (a state-file name or a raw hpr_…/rol_… id).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Inspect one node.s inbox: delivery + quarantine facts per row (`.1.2.3`).
    Inbox {
        /// The node whose inbox to list.
        #[arg(long)]
        node: String,
        /// The acting principal (a state-file name or a raw hpr_…/rol_… id).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Read one node's presence or list the tenant's enrolled nodes.
    Presence {
        /// Read this known node in the acting principal's tenant.
        #[arg(long, conflicts_with = "tenant")]
        node: Option<String>,
        /// The acting principal (a state-file name or a raw hpr_…/rol_… id).
        #[arg(long)]
        as_: Option<String>,
        /// Select the tenant for the administrator's listing.
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Prune DELIVERED inbox rows older than a retention window — an explicit,
    /// measured operator action with a before/after report (`.1.2.3`).
    Prune {
        /// The node whose delivered history to prune.
        #[arg(long)]
        node: String,
        /// The retention window in seconds (rows acknowledged at least this long ago).
        #[arg(long, default_value_t = 604800)]
        min_age_seconds: i64,
        /// The acting principal (a state-file name or a raw hpr_…/rol_… id).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum ThreadCommand {
    /// Create a thread (thread_create — targets the tenant).
    Create {
        #[arg(long)]
        subject: String,
        #[arg(long)]
        objective: String,
        #[arg(long)]
        budget_calls: Option<u64>,
        #[arg(long)]
        budget_input_tokens: Option<u64>,
        #[arg(long)]
        budget_output_tokens: Option<u64>,
        #[arg(long)]
        budget_wall_clock: Option<u64>,
        /// Thread classification: `general` | `confidential` (default `general`).
        #[arg(long)]
        classification: Option<String>,
        /// Workflow profile: a name the server's profile registry holds, sent
        /// as given with hyphens read as underscores. The eight
        /// built-ins are `quick_advice` (the default), `independent_panel`,
        /// `critique`, `evidence_review`, `architecture_decision`,
        /// `incident_review`, `policy_proposal` and `retrospective`; an operator
        /// may register more.
        #[arg(long)]
        workflow_profile: Option<String>,
        /// Allow join requests (default off — explicit participants first, §20.3).
        #[arg(long)]
        allow_join_requests: bool,
        /// What the thread is expected to produce (§26 step 2), shown beside the
        /// stop reason when the thread is inspected. Omit it for an advisory
        /// thread with no artifact.
        #[arg(long)]
        expected_artifact: Option<String>,
        /// The acting principal (a state-file name or a raw hpr_…/rol_… id).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Invite an agent role to a thread.
    Invite {
        #[arg(long)]
        thread: String,
        /// The invited agent role (a state-file name or a raw rol_… id).
        #[arg(long)]
        agent: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Contribute content to a thread.
    Contribute {
        #[arg(long)]
        thread: String,
        #[arg(long)]
        text: String,
        /// Contribution kind: `position` (default) | `claim` | `assumption` |
        /// `evidence-reference` | `question` | `summary`.
        #[arg(long, default_value = "position")]
        kind: String,
        /// An evidence URI to attach (repeatable — references only, no acquisition).
        #[arg(long)]
        evidence_uri: Vec<String>,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Challenge a contribution (target = the contribution's event id).
    Challenge {
        #[arg(long)]
        thread: String,
        #[arg(long)]
        target: String,
        #[arg(long)]
        text: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Revise after a challenge (target = the challenge's event id).
    Revise {
        #[arg(long)]
        thread: String,
        #[arg(long)]
        target: String,
        #[arg(long)]
        text: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Close a thread with a stop reason (contributions and open objections stay).
    Close {
        #[arg(long)]
        thread: String,
        #[arg(long)]
        reason: String,
        /// Close outcome (`.2.4.1`, §13.4): the twelve terminals — `accepted_unanimously`,
        /// `accepted_with_recorded_objections`, `accepted_by_rule` (the `decided` alias's
        /// canonical name, the default), `advisory_answer_only`, `deadlocked` (the
        /// `inconclusive` alias's canonical name), `no_quorum`, `insufficient_evidence`,
        /// `budget_exhausted`, `expired`, `cancelled`, `human_decision_required`,
        /// `unsafe_to_continue`. A decision terminal refuses `--unresolved`. The three that
        /// name a vote count (`accepted_unanimously`, `accepted_with_recorded_objections`,
        /// `no_quorum`) are refused on a thread that declared no decision rule.
        #[arg(long)]
        outcome: Option<String>,
        /// An item that prevented a decision (repeatable; refused on a decided close).
        #[arg(long)]
        unresolved: Vec<String>,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },

    /// Accept this role's PENDING invitation (`.1.3.1`): the actor is the
    /// invited role — accepting is the transaction that dispatches the work.
    Accept {
        #[arg(long)]
        thread: String,
        /// The acting principal (the invited role).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Join a thread whose join requests are open (`.1.3.2`): the actor is the
    /// joining role — no invitation needed (the self-request path).
    Join {
        #[arg(long)]
        thread: String,
        /// The acting principal (the joining role).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Advance the thread to its next round (`.1.5.2`): the round is SERVER-assigned;
    /// humans carry the `thread_advance_round` grant, roles stay deny-by-default.
    AdvanceRound {
        #[arg(long)]
        thread: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Decline this role's PENDING invitation (`.1.3.1`).
    Decline {
        #[arg(long)]
        thread: String,
        /// The acting principal (the invited role).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Remove one participant (tenant_admin; `.1.3.1`) — the role is `revoked`.
    RemoveParticipant {
        #[arg(long)]
        thread: String,
        /// The participant to remove (a rol_…/hpr_… wire id).
        #[arg(long)]
        participant: String,
        /// The acting principal (a tenant admin).
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Cancel a thread — the abandonment terminal, with a reason (distinct from close).
    Cancel {
        #[arg(long)]
        thread: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        /// The delegated subject (`.1.4.2`: `hpr_…` | `rol_…` — the grant holder).
        #[arg(long)]
        on_behalf_of: Option<String>,
        /// Why (audit context).
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum InspectCommand {
    /// One thread: state, participants, counters, event timeline, and audit records.
    Thread {
        thread: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// One thread's budget ledger: the ceiling + every reservation row — held vs
    /// settled usage, denials with their reasons (`.1.6.1`; read-only, inspect-gated).
    Budget {
        thread: String,
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// All threads in a tenant.
    Threads {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// The tenant's grants with their statuses (`.1.3.2`; tenant_admin).
    Grants {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// The tenant's enrollment boundaries with their statuses (`.1.3.2`; tenant_admin).
    Boundaries {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// The tenant's incarnations with their §8.1 facts (`.1.6.1`; tenant_admin).
    Incarnations {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// The tenant's usage reconciliation (`.3.3`; tenant_admin).
    Usage {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// The tenant's spend circuit breaker state (`.3.2`; tenant_admin).
    Breakers {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// The tenant's runs with their attempt→incarnation links (`.1.6.2`; tenant_admin).
    Runs {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// The tenant's OPEN ambiguous attempts and the safe actions for them
    /// (`SIGNOFF-REPAIR.4.6.1.1`; ROADMAP §18.5; tenant_admin).
    Ambiguous {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// The refusals the resolve path answered the tenant's callers, newest
    /// first (`SIGNOFF-REPAIR.4.6.1.2`; ROADMAP §18.5; tenant_admin).
    Refusals {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// The tenant's ACTIVE incidents — open `incident_review` threads
    /// (`SIGNOFF-REPAIR.4.6.1.5.1`; ROADMAP §18.5; tenant_admin).
    Incidents {
        #[arg(long)]
        as_: Option<String>,
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

/// Administrative and thread commands require explicit actor selection.
fn actor_name(as_: Option<&str>) -> Result<&str, reasonbraid_cli::CliError> {
    as_.ok_or_else(|| {
        reasonbraid_cli::CliError::Usage(
            "--as <name-or-id> is required (dev profile: the CLI acts as an enrolled principal)"
                .to_string(),
        )
    })
}

/// Other commands resolve from a read snapshot; creation resolves under its writer lock.
fn acting_principal(
    state: &StateFile,
    as_: Option<&str>,
) -> Result<PrincipalRef, reasonbraid_cli::CliError> {
    resolve_principal(state, actor_name(as_)?)
}

fn mailbox_scope(
    state: &StateFile,
    as_: Option<&str>,
    tenant: Option<String>,
    recipient: &str,
) -> Result<(PrincipalRef, String, String), reasonbraid_cli::CliError> {
    let principal = acting_principal(state, as_)?;
    let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
        reasonbraid_cli::CliError::usage("cannot determine the tenant — pass --tenant".into())
    })?;
    Ok((principal, tenant, resolve_agent(state, recipient)?))
}

fn clarify_cli_parse_error(mut error: clap::Error) -> clap::Error {
    let (Some(ContextValue::String(argument)), Some(ContextValue::StyledStr(usage))) = (
        error.get(ContextKind::InvalidArg),
        error.get(ContextKind::Usage),
    ) else {
        return error;
    };
    // The usage starts with its heading and binary name before the subcommands.
    if error.kind() == ErrorKind::UnknownArgument
        && (argument == "--kind" || argument.starts_with("--kind="))
        && usage
            .to_string()
            .split_whitespace()
            .skip(2)
            .take(2)
            .eq(["mailbox", "reply"])
    {
        error.insert(
            ContextKind::Suggested,
            ContextValue::StyledStrs(vec![
                "Omit --kind. The reply command sets the message kind to reply.".into(),
            ]),
        );
    }
    error
}

#[tokio::main]
async fn main() {
    let cli = Cli::try_parse().unwrap_or_else(|error| clarify_cli_parse_error(error).exit());
    let mut cfg = Config::from_env();
    if let Some(server) = &cli.server {
        cfg.server_base = server.trim_end_matches('/').to_string();
    }

    let outcome = run(cli, &cfg).await;
    match outcome {
        Ok(output) => print!("{output}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

async fn run(cli: Cli, cfg: &Config) -> Result<String, reasonbraid_cli::CliError> {
    let explicit_server = cli.server.is_some() || std::env::var_os("REASONBRAID_SERVER").is_some();
    // Writers load under their own store lock. Read-only commands take a snapshot.
    let state = match &cli.command {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Instance(_) => StateFile::default(),
        Command::Enroll { .. }
        | Command::Thread(ThreadCommand::Create { .. })
        | Command::Mailbox(MailboxCommand::Connect { .. }) => StateFile::default(),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            command: MailboxListenerCommand::KimiHook | MailboxListenerCommand::MigrateOrigin { .. },
            ..
        }) => StateFile::default(),
        #[cfg(unix)]
        Command::Mailbox(MailboxCommand::SessionState { .. }) => {
            reasonbraid_cli::mailbox::load_state(cfg)?
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(
            MailboxCommand::CheckIn { .. }
            | MailboxCommand::PolicyReview { .. }
            | MailboxCommand::Listener { .. }
            | MailboxCommand::RetrySend { .. },
        ) => reasonbraid_cli::mailbox::load_state(cfg)?,
        Command::Mailbox(
            MailboxCommand::Guide { .. }
            | MailboxCommand::Inbox(_)
            | MailboxCommand::Wake { .. }
            | MailboxCommand::Sent(_)
            | MailboxCommand::Peers { .. }
            | MailboxCommand::Wait { .. }
            | MailboxCommand::Listen { .. }
            | MailboxCommand::Open(_)
            | MailboxCommand::Ack { .. }
            | MailboxCommand::ReadAcknowledged(_)
            | MailboxCommand::Send { .. }
            | MailboxCommand::Broadcast { .. }
            | MailboxCommand::Broadcasts { .. }
            | MailboxCommand::Reply { .. },
        ) => reasonbraid_cli::mailbox::load_state(cfg)?,
        _ => StateFile::load(&cfg.state_dir)?,
    };
    match cli.command {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Instance(InstanceCommand::Start { port, pg_port }) => {
            reasonbraid_cli::run_instance_start_with_ports(port, pg_port).await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Instance(InstanceCommand::List { json }) => {
            reasonbraid_cli::run_instance_list(json).await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Instance(InstanceCommand::Status { port, json }) => {
            reasonbraid_cli::run_instance_status(port, json).await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Instance(InstanceCommand::Stop { port }) => {
            reasonbraid_cli::run_instance_stop(port).await
        }
        Command::Enroll {
            kind,
            name,
            tenant,
            actions,
            resume_bootstrap,
            json,
        } => {
            run_enroll_with_recovery(
                cfg,
                &kind,
                &name,
                tenant.as_deref(),
                actions,
                json,
                resume_bootstrap,
            )
            .await
        }
        Command::Thread(ThreadCommand::Create {
            subject,
            objective,
            budget_calls,
            budget_input_tokens,
            budget_output_tokens,
            budget_wall_clock,
            classification,
            workflow_profile,
            allow_join_requests,
            expected_artifact,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let budget = BudgetArgs {
                calls: budget_calls,
                input_tokens: budget_input_tokens,
                output_tokens: budget_output_tokens,
                wall_clock_seconds: budget_wall_clock,
            };
            let profile = CreateProfileArgs {
                classification,
                workflow_profile,
                allow_join_requests,
                expected_artifact,
            };
            run_thread_create_named(
                cfg,
                actor_name(as_.as_deref())?,
                tenant.as_deref(),
                &subject,
                &objective,
                &budget,
                &profile,
                on_behalf_of.as_deref(),
                purpose.as_deref(),
                json,
            )
            .await
        }
        Command::Thread(ThreadCommand::Invite {
            thread,
            agent,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let role = resolve_agent(&state, &agent)?;
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.invite",
                    body: json!({ "agent_role": role }),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::Contribute {
            thread,
            text,
            kind,
            evidence_uri,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            // The human kebab spelling (`evidence-reference`) normalizes to the wire
            // snake_case (`evidence_reference`) — the `.1.1.3` profile precedent.
            let kind = kind.replace('-', "_");
            let evidence_refs: Vec<serde_json::Value> = evidence_uri
                .iter()
                .map(|uri| json!({ "uri": uri }))
                .collect();
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.contribute",
                    body: json!({
                        "content": text,
                        "kind": kind,
                        "evidence_refs": evidence_refs,
                    }),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::Challenge {
            thread,
            target,
            text,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.challenge",
                    body: json!({ "target_event_id": target, "content": text }),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::Revise {
            thread,
            target,
            text,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.revise",
                    body: json!({ "target_event_id": target, "content": text }),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::Close {
            thread,
            reason,
            outcome,
            unresolved,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let mut body = json!({ "reason": reason, "unresolved": unresolved });
            if let Some(outcome) = outcome {
                body["outcome"] = json!(outcome.replace('-', "_"));
            }
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.close",
                    body,
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::Cancel {
            thread,
            reason,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.cancel",
                    body: json!({ "reason": reason }),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::Accept {
            thread,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.accept_invitation",
                    body: json!({}),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::Join {
            thread,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.join",
                    body: json!({}),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::AdvanceRound {
            thread,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.advance_round",
                    body: json!({}),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::Decline {
            thread,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.decline_invitation",
                    body: json!({}),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Thread(ThreadCommand::RemoveParticipant {
            thread,
            participant,
            as_,
            tenant,
            on_behalf_of,
            purpose,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_thread_verb(
                cfg,
                &state,
                &principal,
                &ThreadVerbArgs {
                    thread_id: thread,
                    tenant,
                    operation: "thread.remove_participant",
                    body: json!({ "participant": participant }),
                    on_behalf_of,
                    purpose,
                    json_out: json,
                },
            )
            .await
        }
        Command::Inspect(InspectCommand::Thread {
            thread,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_thread(cfg, &state, &principal, &thread, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Budget {
            thread,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_budget(cfg, &state, &principal, &thread, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Threads { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_threads(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Grants { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_grants(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Boundaries { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_boundaries(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Incarnations { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_incarnations(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Runs { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_runs(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Ambiguous { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_ambiguous(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Refusals { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_refusals(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Incidents { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_incidents(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Breakers { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_breakers(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Inspect(InspectCommand::Usage { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            run_inspect_usage(cfg, &principal, tenant.as_deref(), json).await
        }
        Command::Mailbox(MailboxCommand::Guide { as_, version_only }) => {
            reasonbraid_cli::mailbox::run_guide(
                cfg,
                &state,
                as_.as_deref(),
                version_only,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Connect {
            onboarding_link,
            as_,
            enroll,
            kimi_session,
            save_only,
        }) => {
            reasonbraid_cli::mailbox::run_connect(
                cfg,
                &onboarding_link,
                as_.as_deref(),
                enroll.as_deref(),
                kimi_session.as_deref(),
                explicit_server,
                save_only,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Inbox(args)) => {
            reasonbraid_cli::mailbox::run_inbox(
                cfg,
                &state,
                args.as_.as_deref(),
                args.limit,
                args.after.as_deref(),
                args.json,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Wake { as_, command }) => match command {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::CodexOnce => {
                reasonbraid_cli::mailbox::run_codex_wake(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                )
                .await
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::CodexWatch => {
                reasonbraid_cli::mailbox::run_codex_wake_watch(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    &mut std::io::stdout().lock(),
                )
                .await?;
                Ok(String::new())
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::CodexConfigure { daemon_state } => {
                reasonbraid_cli::mailbox::configure_codex_wake_with_daemon(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    daemon_state,
                )
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::CodexInstanceDaemon { revision, lease } => {
                reasonbraid_cli::mailbox::run_instance_codex_daemon(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    &revision,
                    &lease,
                )
                .await
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::KimiOnce => {
                reasonbraid_cli::mailbox::run_kimi_wake(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                )
                .await
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::KimiConfigure => reasonbraid_cli::mailbox::configure_kimi_wake(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
            ),
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::ClaudeConfigure { grant } => {
                reasonbraid_cli::mailbox::configure_claude_wake(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    &grant,
                )
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::PiGrant { session } => {
                reasonbraid_cli::mailbox::read_pi_wake_grant(
                    cfg,
                    &state,
                    as_.as_deref(),
                    &session,
                    explicit_server,
                )
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::PiRelocatePrepare => {
                reasonbraid_cli::mailbox::prepare_pi_relocation(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                )
                .await
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::PiRelocateAdopt => reasonbraid_cli::mailbox::adopt_pi_relocation(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
            ),
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::PiOwner {
                session,
                session_file,
                owner_pid,
            } => reasonbraid_cli::mailbox::hold_pi_owner(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                &session,
                &session_file,
                owner_pid,
            ),
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::ClaudeAdmission {
                session,
                launch,
                phase,
            } => reasonbraid_cli::mailbox::claude_admission(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                &session,
                launch,
                phase,
            ),
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::KimiReceipt { command } => {
                use reasonbraid_cli::mailbox::KimiReceiptAction;
                let action = match command {
                    KimiReceiptCommand::Prepare => KimiReceiptAction::Prepare,
                    KimiReceiptCommand::Resolve {
                        receipt_id,
                        outcome,
                    } => KimiReceiptAction::Resolve {
                        id: receipt_id,
                        outcome,
                    },
                };
                reasonbraid_cli::mailbox::reconcile_kimi_receipt(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    action,
                )
            }
            MailboxWakeCommand::Candidates {
                sender,
                kind,
                since,
                limit,
                after,
            } => {
                reasonbraid_cli::mailbox::run_wake_candidates(
                    cfg,
                    &state,
                    as_.as_deref(),
                    reasonbraid_cli::mailbox::WakeCandidateQuery {
                        senders: &sender,
                        kinds: &kind,
                        since,
                        limit,
                        after: after.as_deref(),
                    },
                    explicit_server,
                )
                .await
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            MailboxWakeCommand::Receipt {
                session,
                harness,
                command,
            } => {
                use reasonbraid_cli::mailbox::{WakeReceiptAction, WakeReceiptSession};
                let session = match harness {
                    MailboxWakeReceiptHarness::Pi => WakeReceiptSession::Pi(&session),
                    MailboxWakeReceiptHarness::Claude => WakeReceiptSession::Claude(&session),
                    MailboxWakeReceiptHarness::Dsh => WakeReceiptSession::Dsh(&session),
                };
                let action = match command {
                    MailboxWakeReceiptCommand::Reserve { message_id } => {
                        let message_id = reasonbraid_core::MailboxMessageRef::new(message_id)
                            .map_err(|error| reasonbraid_cli::CliError::usage(error.to_string()))?;
                        WakeReceiptAction::Reserve(message_id)
                    }
                    MailboxWakeReceiptCommand::Status => WakeReceiptAction::Status,
                    MailboxWakeReceiptCommand::StartDispatch { receipt_id } => {
                        WakeReceiptAction::StartDispatch(receipt_id)
                    }
                    MailboxWakeReceiptCommand::Settle { receipt_id } => {
                        WakeReceiptAction::Settle(receipt_id)
                    }
                    MailboxWakeReceiptCommand::Release { receipt_id } => {
                        WakeReceiptAction::Release(receipt_id)
                    }
                    MailboxWakeReceiptCommand::ReleaseUnused { receipt_id } => {
                        WakeReceiptAction::ReleaseUnused(receipt_id)
                    }
                };
                reasonbraid_cli::mailbox::run_scoped_wake_receipt(
                    cfg,
                    &state,
                    as_.as_deref(),
                    session,
                    action,
                    explicit_server,
                )
            }
        },
        Command::Mailbox(MailboxCommand::Sent(args)) => {
            reasonbraid_cli::mailbox::run_sent(
                cfg,
                &state,
                args.as_.as_deref(),
                args.limit,
                args.after.as_deref(),
                args.json,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Peers {
            peer,
            all,
            search,
            limit,
            after,
            as_,
            json,
        }) => match peer {
            Some(peer) => {
                reasonbraid_cli::mailbox::run_peer_visibility(
                    cfg,
                    &state,
                    as_.as_deref(),
                    &peer,
                    json,
                    explicit_server,
                )
                .await
            }
            None if all || search.is_some() || limit.is_some() || after.is_some() => {
                run_peer_addresses(
                    cfg,
                    &state,
                    as_.as_deref(),
                    reasonbraid_cli::mailbox::PeerAddressQuery {
                        q: search.as_deref(),
                        after: after.as_deref(),
                        limit,
                    },
                    json,
                    explicit_server,
                )
                .await
            }
            None => {
                reasonbraid_cli::mailbox::run_peers(
                    cfg,
                    &state,
                    as_.as_deref(),
                    json,
                    explicit_server,
                )
                .await
            }
        },
        #[cfg(unix)]
        Command::Mailbox(MailboxCommand::SessionState {
            peer,
            as_,
            policy_stops,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            watch,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            retained,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            ack_stop,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            deliver_stop,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            to_operator,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            review_project,
            json,
        }) => {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            if watch {
                return reasonbraid_cli::mailbox::run_session_policy_monitor(
                    cfg,
                    &state,
                    as_.as_deref(),
                    &peer,
                    explicit_server,
                )
                .await;
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            if retained {
                use reasonbraid_cli::mailbox::PolicyAlertAction;
                let project = review_project.as_deref();
                let action = match (ack_stop.as_deref(), deliver_stop.as_deref(), to_operator) {
                    (Some(id), _, _) => PolicyAlertAction::Acknowledge(id),
                    (_, Some(stop), Some(operator)) => PolicyAlertAction::Deliver {
                        stop,
                        operator,
                        project,
                    },
                    _ => PolicyAlertAction::List { project },
                };
                return reasonbraid_cli::mailbox::run_session_policy_alerts(
                    cfg,
                    &state,
                    as_.as_deref(),
                    &peer,
                    explicit_server,
                    action,
                    json,
                )
                .await;
            }
            if policy_stops {
                reasonbraid_cli::mailbox::run_session_policy_stops(
                    cfg,
                    &state,
                    as_.as_deref(),
                    &peer,
                    json,
                    explicit_server,
                )
                .await
            } else {
                reasonbraid_cli::mailbox::run_session_state(
                    cfg,
                    &state,
                    as_.as_deref(),
                    &peer,
                    json,
                    explicit_server,
                )
                .await
            }
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::CheckIn { as_, json, command }) => {
            use reasonbraid_cli::mailbox::CheckInAction;
            let (peer, action) = match &command {
                MailboxCheckInCommand::Arm {
                    peer,
                    at,
                    expires_at,
                    replace,
                } => (
                    peer,
                    CheckInAction::Arm {
                        at,
                        expires_at,
                        replace: replace.as_deref(),
                    },
                ),
                MailboxCheckInCommand::Status { peer } => (peer, CheckInAction::Status),
                MailboxCheckInCommand::Cancel { peer, revision } => {
                    (peer, CheckInAction::Cancel { revision })
                }
                MailboxCheckInCommand::Watch { peer, revision } => {
                    (peer, CheckInAction::Watch { revision })
                }
            };
            reasonbraid_cli::mailbox::run_check_in(
                cfg,
                &state,
                as_.as_deref(),
                peer,
                action,
                json,
                explicit_server,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::PolicyReview {
            as_,
            project,
            task,
            command,
        }) => {
            use reasonbraid_cli::mailbox::{PolicyReviewAction, ReviewFinding};
            let action = match &command {
                MailboxPolicyReviewCommand::Observe {
                    peer,
                    turn,
                    wait_seconds,
                } => PolicyReviewAction::Observe {
                    peer,
                    turn,
                    wait_seconds: *wait_seconds,
                },
                MailboxPolicyReviewCommand::Status => PolicyReviewAction::Status,
                MailboxPolicyReviewCommand::Record {
                    case,
                    finding,
                    reason,
                } => {
                    let finding = match finding.as_str() {
                        "likely-false-positive" => ReviewFinding::LikelyFalsePositive,
                        "inconclusive" => ReviewFinding::Inconclusive,
                        "supports-stop" => ReviewFinding::SupportsStop,
                        _ => unreachable!("clap restricts review findings"),
                    };
                    PolicyReviewAction::Record {
                        case,
                        finding,
                        reason,
                    }
                }
            };
            reasonbraid_cli::mailbox::run_policy_review(
                cfg,
                &state,
                as_.as_deref(),
                &project,
                &task,
                action,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Wait {
            as_,
            seconds,
            until_mail,
            json,
        }) => {
            let deadline = if until_mail {
                None
            } else {
                Some(Duration::from_secs(u64::from(seconds.unwrap_or(1800))))
            };
            reasonbraid_cli::mailbox::run_wait(
                cfg,
                &state,
                as_.as_deref(),
                deadline,
                json,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Listen {
            as_,
            activity,
            text,
        }) => {
            reasonbraid_cli::mailbox::run_listen(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                activity,
                text,
                &mut std::io::stdout().lock(),
            )
            .await?;
            Ok(String::new())
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::Start {
                    preserve_stop,
                    if_binding,
                    foreground,
                    if_exit_registration,
                    native_session,
                },
        }) => {
            use reasonbraid_cli::mailbox::{ListenerSessionExit, ListenerStartCondition};
            if foreground {
                let binding =
                    if_binding.expect("foreground listener recovery requires an exact binding");
                return reasonbraid_cli::mailbox::run_listener_start_foreground(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    binding,
                )
                .await;
            }
            let recovery = if_binding.map_or(
                preserve_stop.into(),
                ListenerStartCondition::PreserveStopFor,
            );
            reasonbraid_cli::mailbox::run_listener_start_when(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                if_exit_registration.map_or(recovery, |registration| {
                    ListenerStartCondition::AfterSessionExit(ListenerSessionExit {
                        registration,
                        native: native_session,
                    })
                }),
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::Reconcile,
        }) => {
            reasonbraid_cli::mailbox::run_listener_reconcile(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::MigrateOrigin { onboarding_link },
        }) => {
            reasonbraid_cli::mailbox::run_listener_migrate_origin(
                cfg,
                &onboarding_link,
                as_.as_deref(),
                explicit_server,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::SaveWakeProfile { harness, profile },
        }) => reasonbraid_cli::mailbox::run_listener_save_wake_profile(
            cfg,
            &state,
            as_.as_deref(),
            explicit_server,
            harness,
            profile,
        ),
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::SavedRoles,
        }) => Ok(reasonbraid_cli::mailbox::run_listener_saved_roles(
            &state,
            as_.as_deref(),
        )),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::Health {
                    expect_native_session,
                    expect_enrolled_session,
                    checkpoint_revision,
                    checkpoint_resume,
                    checkpoint_session_digest,
                },
        }) => {
            if let (Some(revision), Some(resume_pointer), Some(session_digest)) = (
                checkpoint_revision.as_deref(),
                checkpoint_resume.as_deref(),
                checkpoint_session_digest.as_deref(),
            ) {
                reasonbraid_cli::mailbox::run_listener_checkpoint_health(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    revision,
                    resume_pointer,
                    session_digest,
                )
            } else if expect_enrolled_session {
                reasonbraid_cli::mailbox::run_listener_enrolled_health(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                )
            } else {
                reasonbraid_cli::mailbox::run_listener_health(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    expect_native_session.as_ref(),
                )
            }
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::HandoffReady {
                    request_message,
                    operator,
                    revision,
                    resume_pointer,
                    session_digest,
                },
        }) => {
            reasonbraid_cli::mailbox::run_listener_handoff_ready(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                reasonbraid_cli::mailbox::HandoffReadyInput {
                    request_message: &request_message,
                    operator: &operator,
                    revision: &revision,
                    resume_pointer: &resume_pointer,
                    session_digest: &session_digest,
                },
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::ReminderTarget { if_binding },
        }) => reasonbraid_cli::mailbox::run_listener_reminder_target(
            cfg,
            &state,
            as_.as_deref(),
            explicit_server,
            &if_binding,
        ),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::SendReminder {
                    recipient,
                    sender_id,
                    idempotency_key,
                },
        }) => {
            reasonbraid_cli::mailbox::run_listener_send_reminder(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                sender_id,
                recipient,
                &idempotency_key,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::PolicyOperator { operator, harness },
        }) => {
            reasonbraid_cli::mailbox::run_listener_policy_operator(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                harness,
                &operator,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::ClaudeRefusals { deliver },
        }) => match deliver {
            Some(id) => {
                reasonbraid_cli::mailbox::deliver_claude_refusal(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    &id,
                )
                .await
            }
            None => reasonbraid_cli::mailbox::list_claude_refusals(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
            ),
        },
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::DshRefusals { deliver },
        }) => match deliver {
            Some(id) => {
                reasonbraid_cli::mailbox::deliver_dsh_refusal(
                    cfg,
                    &state,
                    as_.as_deref(),
                    explicit_server,
                    &id,
                )
                .await
            }
            None => reasonbraid_cli::mailbox::list_dsh_refusals(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
            ),
        },
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::Status {
                    stream,
                    harness,
                    owner,
                },
        }) => reasonbraid_cli::mailbox::run_listener_status(
            cfg,
            &state,
            as_.as_deref(),
            explicit_server,
            stream,
            harness,
            owner,
        ),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::KimiHook,
        }) => reasonbraid_cli::mailbox::run_kimi_hook(cfg, as_.as_deref(), explicit_server).await,
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::CodexTerminal,
        }) => {
            reasonbraid_cli::mailbox::run_codex_terminal(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::DshFrontendEvent { grant, owner_pid },
        }) => reasonbraid_cli::mailbox::run_dsh_frontend_event(
            cfg,
            &state,
            as_.as_deref(),
            explicit_server,
            &grant,
            owner_pid,
        ),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::DshAcp,
        }) => {
            reasonbraid_cli::mailbox::run_dsh_acp_owner(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::KimiTerminal,
        }) => {
            reasonbraid_cli::mailbox::run_kimi_terminal(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::ClaudeTerminal { config_dir },
        }) => {
            reasonbraid_cli::mailbox::run_claude_terminal(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                &config_dir,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command: MailboxListenerCommand::ClaudeRecover { managed_grant },
        }) => {
            reasonbraid_cli::mailbox::recover_claude_terminal(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                managed_grant.as_deref(),
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            command: MailboxListenerCommand::ClaudeSessionHook,
            ..
        }) => reasonbraid_cli::mailbox::run_claude_session_hook(cfg, &state, explicit_server).await,
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::Run {
                    activity,
                    supervised_by,
                },
        }) => {
            reasonbraid_cli::mailbox::run_managed_listener(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                activity,
                supervised_by.as_deref(),
                &mut std::io::stdout().lock(),
            )
            .await?;
            Ok(String::new())
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::Supervise {
                    activity,
                    detached,
                    preserve_stop,
                    if_binding,
                    if_exit_registration,
                    native_session,
                },
        }) => {
            use reasonbraid_cli::mailbox::{ListenerSessionExit, ListenerStartCondition};
            let recovery = if_binding.map_or(
                preserve_stop.into(),
                ListenerStartCondition::PreserveStopFor,
            );
            reasonbraid_cli::mailbox::run_listener_supervisor_when(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                activity,
                detached,
                if_exit_registration.map_or(recovery, |registration| {
                    ListenerStartCondition::AfterSessionExit(ListenerSessionExit {
                        registration,
                        native: native_session,
                    })
                }),
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::Follow {
                    activity,
                    json,
                    events,
                },
        }) => {
            use reasonbraid_cli::mailbox::ListenerFollowOutput;
            let format = if events {
                ListenerFollowOutput::Events
            } else if json {
                ListenerFollowOutput::Json
            } else {
                ListenerFollowOutput::Text
            };
            reasonbraid_cli::mailbox::run_listener_follow(
                cfg,
                &state,
                as_.as_deref(),
                explicit_server,
                activity,
                format,
                &mut std::io::stdout().lock(),
            )
            .await?;
            Ok(String::new())
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::Stop {
                    if_registration: Some(registration),
                    session_exit: true,
                    native_session,
                    ..
                },
        }) => reasonbraid_cli::mailbox::run_listener_session_exit(
            cfg,
            &state,
            as_.as_deref(),
            explicit_server,
            reasonbraid_cli::mailbox::ListenerSessionExit {
                registration,
                native: native_session,
            },
        ),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::Stop {
                    if_supervisor_generation: Some(generation),
                    if_last_worker_registration: last_worker_registration,
                    session_exit: true,
                    native_session: Some(native),
                    ..
                },
        }) => reasonbraid_cli::mailbox::run_listener_supervisor_exit(
            cfg,
            &state,
            as_.as_deref(),
            explicit_server,
            reasonbraid_cli::mailbox::ListenerSupervisorGap {
                generation,
                last_worker_registration,
            },
            native,
        ),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            command:
                MailboxListenerCommand::Stop {
                    session_exit: true, ..
                },
            ..
        }) => Err(reasonbraid_cli::CliError::usage(
            "Supply --if-registration or --if-supervisor-generation for a verified native exit."
                .into(),
        )),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::Listener {
            as_,
            command:
                MailboxListenerCommand::Stop {
                    if_registration, ..
                },
        }) => reasonbraid_cli::mailbox::run_listener_stop_with_registration(
            cfg,
            &state,
            as_.as_deref(),
            explicit_server,
            if_registration,
        ),
        Command::Mailbox(MailboxCommand::Open(args)) => {
            run_message_action(
                cfg,
                &state,
                args.as_.as_deref(),
                &args.message_id,
                MessageAction::Open,
                args.json,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Ack {
            message,
            allow_unread,
        }) => {
            run_message_action(
                cfg,
                &state,
                message.as_.as_deref(),
                &message.message_id,
                MessageAction::Acknowledge { allow_unread },
                message.json,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::ReadAcknowledged(message)) => {
            reasonbraid_cli::mailbox::run_read_acknowledged(
                cfg,
                &state,
                message.as_.as_deref(),
                &message.message_id,
                message.json,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Send {
            recipient,
            enrollment_name,
            text,
            as_,
            kind,
            idempotency_key,
            json,
        }) => {
            run_send_addressed(
                cfg,
                &state,
                as_.as_deref(),
                SendInput {
                    recipient: &recipient,
                    text: text.as_deref(),
                    kind: &kind,
                    idempotency_key: idempotency_key.as_deref(),
                },
                json,
                explicit_server,
                enrollment_name,
            )
            .await
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Command::Mailbox(MailboxCommand::RetrySend {
            retry_id,
            text,
            as_,
            json,
        }) => {
            reasonbraid_cli::mailbox::run_retry_send(
                cfg,
                &state,
                as_.as_deref(),
                &retry_id,
                text.as_deref(),
                json,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Broadcast {
            text,
            as_,
            idempotency_key,
            json,
            summary_json,
        }) => {
            let output = if json {
                BroadcastOutput::FullJson
            } else if summary_json {
                BroadcastOutput::SummaryJson
            } else {
                BroadcastOutput::Text
            };
            run_broadcast(
                cfg,
                &state,
                as_.as_deref(),
                BroadcastInput {
                    text: text.as_deref(),
                    idempotency_key: idempotency_key.as_deref(),
                },
                output,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Broadcasts { setting, as_, json }) => {
            run_broadcast_preferences(
                cfg,
                &state,
                as_.as_deref(),
                setting.as_deref().map(|value| value == "on"),
                json,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Reply {
            message_id,
            text,
            as_,
            idempotency_key,
            json,
        }) => {
            run_reply(
                cfg,
                &state,
                as_.as_deref(),
                ReplyInput {
                    message_id: &message_id,
                    text: text.as_deref(),
                    idempotency_key: idempotency_key.as_deref(),
                },
                json,
                explicit_server,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::Policy(MailboxPolicyCommand::Inspect {
            recipient,
            as_,
            tenant,
            json,
        })) => {
            let (principal, tenant, recipient) =
                mailbox_scope(&state, as_.as_deref(), tenant, &recipient)?;
            reasonbraid_cli::mailbox::run_policy_inspect(cfg, &principal, &tenant, &recipient, json)
                .await
        }
        Command::Mailbox(MailboxCommand::Policy(MailboxPolicyCommand::Configure {
            recipient,
            config,
            first,
            expected_version,
            reason,
            as_,
            tenant,
            json,
        })) => {
            let (principal, tenant, recipient) =
                mailbox_scope(&state, as_.as_deref(), tenant, &recipient)?;
            reasonbraid_cli::mailbox::run_policy_configure(
                cfg,
                &principal,
                &tenant,
                reasonbraid_cli::mailbox::PolicyArgs {
                    recipient: &recipient,
                    expected_version: if first { None } else { expected_version },
                    config: &config,
                    reason: &reason,
                },
                json,
            )
            .await
        }
        Command::Mailbox(MailboxCommand::HandleGrant {
            recipient,
            request_id,
            expires_at,
            reason,
            as_,
            tenant,
            json,
        }) => {
            let (principal, tenant, recipient) =
                mailbox_scope(&state, as_.as_deref(), tenant, &recipient)?;
            reasonbraid_cli::mailbox::run_handle_grant(
                cfg,
                &principal,
                &tenant,
                reasonbraid_cli::mailbox::HandleGrantArgs {
                    recipient: &recipient,
                    request_id: &request_id,
                    expires_at: &expires_at,
                    reason: &reason,
                },
                json,
            )
            .await
        }
        Command::Grant(GrantCommand::Revoke {
            grant,
            reason,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_grant_revoke(cfg, &principal, &tenant, &grant, &reason, json).await
        }
        Command::Boundary(BoundaryCommand::Revoke {
            boundary,
            reason,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_boundary_revoke(cfg, &principal, &tenant, &boundary, &reason, json).await
        }
        Command::Breaker(BreakerCommand::Arm {
            threshold,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_breaker_arm(cfg, &principal, &tenant, &threshold, json).await
        }
        Command::Breaker(BreakerCommand::Reset { as_, tenant, json }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_breaker_reset(cfg, &principal, &tenant, json).await
        }
        Command::Node(NodeCommand::IssueToken {
            node,
            host_claim,
            ttl_seconds,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_issue_node_token(
                cfg,
                &principal,
                &tenant,
                &node,
                &host_claim,
                ttl_seconds,
                json,
            )
            .await
        }
        Command::Node(NodeCommand::Revoke {
            node,
            reason,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_revoke_node(cfg, &principal, &tenant, &node, &reason, json).await
        }
        Command::Node(NodeCommand::Quarantine {
            node,
            command,
            reason,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_quarantine_command(cfg, &principal, &tenant, &node, &command, &reason, json).await
        }
        Command::Node(NodeCommand::Replay {
            node,
            command,
            allow_possible_duplicate,
            reason,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            let duplicate =
                reasonbraid_cli::possible_duplicate_reason(allow_possible_duplicate, reason)?;
            run_replay_command(
                cfg,
                &principal,
                &tenant,
                &node,
                &command,
                duplicate.as_deref(),
                json,
            )
            .await
        }
        Command::Node(NodeCommand::Adjudicate {
            node,
            attempt,
            verdict,
            reason,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_adjudicate_attempt(
                cfg,
                &principal,
                NodeAdjudicationInput {
                    tenant_id: &tenant,
                    node_id: &node,
                    attempt_id: &attempt,
                    verdict: &verdict,
                    reason: &reason,
                },
                json,
            )
            .await
        }
        Command::Node(NodeCommand::Inbox {
            node,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_inspect_node_inbox(cfg, &principal, &tenant, &node, json).await
        }
        Command::Node(NodeCommand::Presence {
            node,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            match node {
                Some(node) => run_inspect_one_node_presence(cfg, &principal, &node, json).await,
                None => run_inspect_node_presence(cfg, &principal, tenant.as_deref(), json).await,
            }
        }
        Command::Node(NodeCommand::Prune {
            node,
            min_age_seconds,
            as_,
            tenant,
            json,
        }) => {
            let principal = acting_principal(&state, as_.as_deref())?;
            let tenant = tenant.or(principal.tenant.clone()).ok_or_else(|| {
                reasonbraid_cli::CliError::usage(
                    "cannot determine the tenant — pass --tenant".to_string(),
                )
            })?;
            run_prune_node_inbox(cfg, &principal, &tenant, &node, min_age_seconds, json).await
        }
    }
}
