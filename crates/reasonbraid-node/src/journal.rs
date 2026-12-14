//! The WP3 node journal (`PHASE-0.3.1`): SQLite in WAL mode with an explicit,
//! inspectable durability profile — and honest handling of a crash after a possible
//! provider dispatch.
//!
//! # Durability profile
//!
//! [`Journal::open`] applies WAL + `synchronous=FULL` to every connection, verifies
//! both took effect, and records the profile in the `journal_meta` table
//! (`ROADMAP.md` §11.4: "Select and document synchronous mode…"; WAL alone is not a
//! power-loss guarantee, so the conservative `FULL` setting is the Phase 0 default).
//! Pragmas are per-connection, so the meta row — not a pragma read — is what the
//! read-only inspection CLI reports.
//!
//! # Boundary-before-boundary ordering
//!
//! `ROADMAP.md` §17.4: the node persists a fact before advancing the corresponding
//! boundary. The critical boundary here is the provider dispatch:
//!
//! 1. [`record_dispatch`] writes `prepared → dispatched` (with the
//!    `provider_request_id` when known) and commits **before** the caller invokes the
//!    adapter. The boundary record is durable and visible to other connections first.
//! 2. A crash after that commit but before a result is recorded leaves the attempt
//!    `dispatched`. [`recover`] reclassifies it as `outcome_unknown` — the node may or
//!    may not have dispatched; it cannot know, so it does not guess and does not retry
//!    silently (`KICKOFF.md` WP3, kill-risk Q4).
//! 3. A crash before `record_dispatch` leaves the attempt `prepared`, which `recover`
//!    reports as `safe_to_redeliver` — the boundary was never crossed.
//! 4. The only path out of ambiguity is proof or adjudication: [`prove_result`] lands
//!    `outcome_unknown → completed|failed_known` with the adapter's evidence (the
//!    §11.3 provider-lookup recovery edges), and [`reconcile`] records an authorized
//!    `reconciled` adjudication.
//!
//! # The state machine stays in `reasonbraid-core`
//!
//! Every status change is validated against
//! [`reasonbraid_core::ProviderAttemptState::apply`] before it is written, so the
//! journal can never reach a state the domain machine forbids — the honest-ambiguity
//! edges (`outcome_unknown → completed|failed_known`, the `failed_known` state) live
//! in the core machine (extended in this leaf), not in ad-hoc journal logic.
//!
//! # Clock
//!
//! Generic writers store the caller's clock sample as RFC 3339 text, so tests
//! advance time deterministically. The private
//! node admission/start/call composition samples local time after acquiring its write
//! transaction; its public Node entrypoint accepts no caller-selected instant.

use std::fmt;
use std::path::{Path, PathBuf};

use reasonbraid_core::{
    ProviderAttemptState, ProviderAttemptTransition, TransitionError, UtcTimestamp,
};
use serde::Serialize;
use serde_json::Value;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Executor, Sqlite, SqlitePool};
use uuid::Uuid;

mod adapter_dispatch;
mod attempt_prepare;
mod cached_admission;
mod host_budget;
mod mailbox;
mod retry_admission;
pub use mailbox::{
    MailboxAttemptSnapshot, MailboxAttemptTransition, MailboxBudgetError, MailboxBudgetRefusal,
    MailboxClaimContext, MailboxClaimSnapshot, MailboxCommandSnapshot, MailboxHostCallHold,
    MailboxJournalError, MailboxLocalHold, MailboxLocalRoot, MailboxPendingReports,
    MailboxRecorded, MailboxReportAcceptance, MailboxReportAcceptanceState,
    MailboxReportDeliveryReceipt, MailboxReportDisposition, MailboxSavedReport,
    MailboxTransportReceipt, MAILBOX_JOURNAL_CHANNEL_VERSION,
};
mod transition;
pub use host_budget::{
    HostBudgetClosure, HostBudgetError, HostBudgetLimits, HostBudgetScope, HostCallEvent,
    HostCallFact, HostCallHold, HostCallUsage, HostMeasuredUsage, HostTurnAccounting,
    HostTurnFinalization, HostTurnOutcome,
};

/// How far this node's clock may differ from the server's before the
/// disagreement is reported (`SIGNOFF-REPAIR.3.4.3.1.2`). Well under
/// `CACHED_ALLOW_TTL_SECONDS`, so a skew large enough to have mattered before
/// the correction is always announced.
const CLOCK_DISAGREEMENT_REPORT_MS: i64 = 5_000;

/// One checked snapshot of the measured server-minus-local clock offset.
///
/// Obtain this through [`Journal::clock_correction`]. It converts evaluation
/// instants only; persisted journal timestamps remain in the local clock domain.
/// This measured estimate is not a secure time source or dispatch authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockCorrection {
    offset_ms: i64,
}

impl ClockCorrection {
    pub(crate) fn from_offset_ms(milliseconds: i64) -> Result<Self, JournalError> {
        // Preserve the symmetric signed offset range so the inverse is valid.
        if milliseconds == i64::MIN {
            return Err(JournalError::CorruptState {
                key: "clock_offset_ms",
                value: milliseconds.to_string(),
            });
        }
        Ok(Self {
            offset_ms: milliseconds,
        })
    }

    /// The measured server-minus-local offset, in milliseconds.
    pub fn milliseconds(self) -> i64 {
        self.offset_ms
    }

    /// Express a local evaluation instant in the server's clock domain.
    pub fn server_time_at(self, local: UtcTimestamp) -> Result<UtcTimestamp, JournalError> {
        self.shift(local, self.offset_ms)
    }

    /// Express a server instant in the local journal's clock domain.
    pub fn local_time_at(self, server: UtcTimestamp) -> Result<UtcTimestamp, JournalError> {
        self.shift(server, -self.offset_ms)
    }

    fn shift(
        self,
        timestamp: UtcTimestamp,
        milliseconds: i64,
    ) -> Result<UtcTimestamp, JournalError> {
        timestamp
            .checked_add_millis(milliseconds)
            .ok_or_else(|| self.range_error())
    }

    fn range_error(self) -> JournalError {
        JournalError::CorruptState {
            key: "clock_offset_ms",
            value: self.milliseconds().to_string(),
        }
    }
}

/// The journal's durability journal mode (`ROADMAP.md` §11.4).
pub const DURABILITY_JOURNAL_MODE: &str = "wal";
/// The journal's durability synchronous mode — `FULL`, the conservative §11.4 default.
pub const DURABILITY_SYNCHRONOUS: &str = "FULL";
/// SQLite's numeric value for `synchronous=FULL`.
const SQLITE_SYNCHRONOUS_FULL: i64 = 2;

/// A typed journal error.
#[derive(Debug)]
pub enum JournalError {
    /// A driver-level failure (including `SQLITE_READONLY` on the read-only CLI handle).
    Sql(sqlx::Error),
    /// The embedded schema migrations failed to apply.
    Migration(sqlx::migrate::MigrateError),
    /// A newer node binary CONTRACTED this journal (a migration named
    /// `NNNN_contract_…` this binary does not know), so it cannot run on it: a
    /// rollback across a contraction is a restore (ROADMAP §17.6, `PHASE-8.6.6.4`).
    Contraction(String),
    /// The domain state machine refused the move (carries aggregate/from/event).
    InvalidTransition(TransitionError),
    /// The file is not a ReasonBraid node journal (missing meta, wrong mode, or not a database).
    NotAJournal(String),
    /// A record that must exist (attempt/command/operation) does not.
    NotFound { what: &'static str, id: String },
    /// A record that must not exist yet already does.
    AlreadyExists { what: &'static str, id: String },
    /// An event id was replayed with a different operation or JSON body.
    EventConflict { event_id: String },
    /// A persisted attempt status is not a wire name this build's registry knows.
    UnknownStatus(String),
    /// A row changed between read and guarded write (should be unreachable under the
    /// single-writer pool, but never silently overwritten).
    ConcurrentChange { what: &'static str, id: String },
    /// A persisted `channel_state` value is not what its key expects (corrupt state).
    CorruptState { key: &'static str, value: String },
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JournalError::Sql(e) => write!(f, "journal database error: {e}"),
            JournalError::Migration(e) => write!(f, "journal migration error: {e}"),
            JournalError::Contraction(refusal) => f.write_str(refusal),
            JournalError::InvalidTransition(e) => write!(f, "invalid attempt transition: {e}"),
            JournalError::NotAJournal(reason) => {
                write!(f, "not a ReasonBraid node journal: {reason}")
            }
            JournalError::NotFound { what, id } => write!(f, "{what} `{id}` not found"),
            JournalError::AlreadyExists { what, id } => write!(f, "{what} `{id}` already exists"),
            JournalError::EventConflict { event_id } => write!(
                f,
                "event `{event_id}` conflicts with its saved operation or payload"
            ),
            JournalError::UnknownStatus(status) => {
                write!(
                    f,
                    "unknown attempt status `{status}` recorded in the journal"
                )
            }
            JournalError::ConcurrentChange { what, id } => {
                write!(
                    f,
                    "{what} `{id}` changed while the transition was being applied"
                )
            }
            JournalError::CorruptState { key, value } => {
                write!(
                    f,
                    "channel state key `{key}` holds an unreadable value `{value}`"
                )
            }
        }
    }
}

impl std::error::Error for JournalError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            JournalError::Sql(e) => Some(e),
            JournalError::Migration(e) => Some(e),
            _ => None,
        }
    }
}

impl From<sqlx::Error> for JournalError {
    fn from(e: sqlx::Error) -> Self {
        JournalError::Sql(e)
    }
}

/// A command received from the control plane, to persist.
pub struct CommandInput<'a> {
    pub command_id: &'a str,
    pub tenant_id: &'a str,
    pub thread_id: &'a str,
    pub payload: &'a Value,
    /// The admitting authorization record id (`.1.5.2`, ADR-008 — the delivery
    /// carries the admission decision; a command without one has no cached
    /// decision and is refused at the dispatch boundary, fail-closed).
    pub authz_ref: Option<&'a str>,
    /// The policy digest the record bound.
    pub policy_digest: Option<&'a str>,
    /// The decision time (RFC 3339) — the freshness TTL runs from it.
    pub decided_at: Option<&'a str>,
    /// The tenant's revocation epoch AT DECISION TIME.
    pub revocation_epoch: Option<i64>,
    /// The server cursor (sequence) this command arrived under — reconnect evidence for `.3.2`.
    pub server_cursor: &'a str,
}

/// The outcome of [`Journal::record_command`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandRecorded {
    /// `true` when the command id was already durable — a transport redelivery.
    pub already_known: bool,
}

/// The outcome of [`Journal::ensure_operation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationRecorded {
    pub operation_id: String,
    /// `false` when the command already had a local operation (deduplicated).
    pub created: bool,
}

/// A proven terminal status for [`Journal::prove_result`]: the adapter supplied proof
/// (a definitive runtime result or a provider status-lookup hit), never a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvenStatus {
    Completed,
    FailedKnown,
}

/// An outgoing event born of an attempt's result, written in the SAME transaction
/// as the transition that produced it (`SIGNOFF-REPAIR.4.4.4.1`). The event belongs
/// to the attempt's own operation, read from the attempt row inside that
/// transaction, so a caller cannot file a result under another operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultEvent {
    pub event_id: String,
    pub payload: Value,
}

/// One attempt row as the inspection surfaces see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
pub struct AttemptSummary {
    pub attempt_id: String,
    pub operation_id: String,
    pub status: String,
    pub provider_request_id: Option<String>,
    pub evidence: Option<String>,
    pub updated_at: String,
}

/// One row of an attempt's before/after boundary ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
pub struct TransitionRow {
    pub seq: i64,
    pub from_status: String,
    pub to_status: String,
    pub at: String,
}

/// A provider attempt and its boundary history at the same journal snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AttemptInspection {
    pub attempt: AttemptSummary,
    pub transitions: Vec<TransitionRow>,
}

/// A journaled command's original receipt and any associated local operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
pub struct CommandInspection {
    pub command_id: String,
    pub tenant_id: String,
    pub thread_id: String,
    pub server_cursor: String,
    pub received_at: String,
    pub operation_id: Option<String>,
}

/// A local operation, its source command and the attempts recorded for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OperationInspection {
    pub operation_id: String,
    pub command_id: String,
    pub created_at: String,
    pub attempts: Vec<AttemptSummary>,
}

/// One outgoing event (with its body, so a pending event can be re-emitted after a
/// crash with its ORIGINAL id — `ROADMAP.md` §17.4 step 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventSummary {
    pub event_id: String,
    pub operation_id: String,
    pub emitted_at: String,
    /// The event body (JSON text), carried verbatim for re-emission.
    pub payload: String,
    /// The original writer's channel version. None for pre-migration/older-writer
    /// rows; a payload subset or today's binary cannot establish that history.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_version: Option<u32>,
}

type OutgoingEventRow = (String, String, String, String, Option<i64>);

fn event_summary(row: OutgoingEventRow) -> Result<EventSummary, JournalError> {
    let (event_id, operation_id, emitted_at, payload, version) = row;
    let channel_version = version
        .map(|version| {
            u32::try_from(version)
                .ok()
                .filter(|version| *version != 0)
                .ok_or_else(|| JournalError::CorruptState {
                    key: "outgoing event channel version",
                    value: version.to_string(),
                })
        })
        .transpose()?;
    Ok(EventSummary {
        event_id,
        operation_id,
        emitted_at,
        payload,
        channel_version,
    })
}

/// One inbox command that is thread work (`PHASE-0.6.2`): its payload carries a
/// `kind` of `contribute` or `revise`. The worker's execution/skip decision reads
/// [`WorkItem::latest_attempt_status`]: `None` or `prepared` is safe to execute
/// (the dispatch boundary was never crossed); anything else is skipped —
/// `outcome_unknown` needs proof or adjudication, the terminal states are done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkItem {
    pub command_id: String,
    pub tenant_id: String,
    pub thread_id: String,
    /// The inbox payload (JSON text), carried verbatim.
    pub payload: String,
    /// The local operation this command created, once it has one.
    pub operation_id: Option<String>,
    /// The latest attempt status for that operation, if any attempt exists.
    pub latest_attempt_status: Option<String>,
    /// That latest attempt's id (`SIGNOFF-REPAIR.4.5.1.1`): a dead letter names
    /// the attempt it refuses, so the server can settle that attempt's hold
    /// when an operator rules on it.
    pub latest_attempt_id: Option<String>,
}

/// The classification produced by [`Journal::recover`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    /// Attempts still `prepared`: the dispatch boundary was never crossed, so the
    /// command is safe to redeliver (classification only — the rows are unchanged).
    pub safe_to_redeliver: Vec<AttemptSummary>,
    /// Attempts that were `dispatched` with no recorded result: the node may have
    /// dispatched, so they are now `outcome_unknown` and must be proven or adjudicated.
    pub now_ambiguous: Vec<AttemptSummary>,
}

/// The journal's inspectable health: the recorded durability profile, connection-level
/// settings, the schema version, and a `quick_check` integrity result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]

pub struct JournalHealth {
    pub journal_mode: String,
    pub synchronous: String,
    pub foreign_keys: i64,
    pub busy_timeout_ms: i64,
    pub user_version: i64,
    pub quick_check: String,
}

/// Row counts by journal section, for the inspection CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalCounts {
    pub commands: i64,
    pub operations: i64,
    pub attempts_prepared: i64,
    pub attempts_dispatched: i64,
    pub attempts_completed: i64,
    pub attempts_failed_before_dispatch: i64,
    pub attempts_failed_known: i64,
    pub attempts_outcome_unknown: i64,
    pub attempts_reconciled: i64,
    pub events_emitted: i64,
    pub events_acked: i64,
}

/// The payload a re-delivery with a FRESH admission decision leaves in the
/// journal (`SIGNOFF-REPAIR.4.4.7.2.1`): the work as FIRST delivered, with only
/// its AUTHORIZATION fields taken from the re-delivery.
///
/// A re-ask is the same command coming back with the possible-duplicate flag and
/// a fresh reservation (the original stays held for the attempt that may have
/// run). Those two fields are what a later decision may change, and they are
/// taken; everything else, the work's kind and every field that says what to do,
/// stays as first delivered. So a re-delivery can widen what the node may
/// risk, and never change what it was asked to do. Before this, the journal
/// took nothing from a re-delivery but the decision facts, and a re-ask could
/// never reach the retry gate.
fn with_refreshed_authorization(mut held: Value, redelivered: &Value) -> Value {
    const AUTHORIZATION: [&str; 2] = ["allow_possible_duplicate", "reservation"];
    if let Some(held) = held.as_object_mut() {
        for field in AUTHORIZATION {
            if let Some(value) = redelivered.get(field) {
                held.insert(field.to_string(), value.clone());
            }
        }
    }
    held
}

/// A node-local journal handle. The pool is capped at ONE connection: the journal is a
/// single-writer local store, and serializing writers makes the state-machine guards
/// (`WHERE status = ?`) authoritative rather than a race-detection net. `Clone` shares
/// the same pool (tests poll from one handle while a task drives another).
#[derive(Debug, Clone)]
pub struct Journal {
    pool: SqlitePool,
    path: PathBuf,
}

impl Journal {
    /// Open (or create) the journal at `path`, apply migrations, and enforce the
    /// durability profile: WAL + `synchronous=FULL`, verified on the live connection
    /// and recorded in `journal_meta` so the read-only CLI can report it.
    pub async fn open(path: impl AsRef<Path>) -> Result<Self, JournalError> {
        let path = path.as_ref().to_path_buf();
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Full)
            .busy_timeout(std::time::Duration::from_secs(5))
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        // ROADMAP §17.6's rollback window (`PHASE-8.6.6.4`): a journal a newer
        // node EXPANDED is tolerated and named; one it CONTRACTED is refused. The
        // plain `migrate!().run()` this replaces refused every newer journal, so a
        // node binary could not be rolled back across a journal migration:
        // `scripts/rehearse_rollback.py --node` measured `VersionMissing(5)`.
        let mut migrator = sqlx::migrate!("./migrations");
        let known: Vec<i64> = migrator.iter().map(|m| m.version).collect();
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master \
             WHERE type = 'table' AND name = '_sqlx_migrations')",
        )
        .fetch_one(&pool)
        .await?;
        let applied: Vec<(i64, String)> = if exists {
            sqlx::query_as(
                "SELECT version, description FROM _sqlx_migrations \
                 WHERE success = 1 ORDER BY version",
            )
            .fetch_all(&pool)
            .await?
        } else {
            Vec::new()
        };
        match reasonbraid_core::schema_window::judge(&known, &applied) {
            Err(ahead) => {
                return Err(JournalError::Contraction(
                    reasonbraid_core::schema_window::contraction_refusal("journal", &ahead),
                ))
            }
            Ok(ahead) if !ahead.is_empty() => eprintln!(
                "rb-node: {}",
                reasonbraid_core::schema_window::expansions_notice("journal", &ahead)
            ),
            Ok(_) => {}
        }
        migrator.set_ignore_missing(true);
        migrator.run(&pool).await.map_err(JournalError::Migration)?;
        let journal = Self { pool, path };
        journal.verify_durability_profile().await?;
        Ok(journal)
    }

    /// Open the journal READ-ONLY for inspection (the `rb-journal` CLI). Never runs
    /// migrations and can never write: SQLite itself refuses every mutating statement.
    /// Concurrent use beside the writer is safe because the journal is in WAL mode.
    pub async fn open_readonly(path: impl AsRef<Path>) -> Result<Self, JournalError> {
        let path = path.as_ref().to_path_buf();
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .read_only(true)
            .busy_timeout(std::time::Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        let journal = Self { pool, path };
        match sqlx::query_scalar::<_, String>(
            "SELECT value FROM journal_meta WHERE key = 'durability_synchronous'",
        )
        .fetch_one(&journal.pool)
        .await
        {
            Ok(_) => Ok(journal),
            Err(sqlx::Error::RowNotFound) => Err(JournalError::NotAJournal(
                "journal_meta lacks the durability profile".to_string(),
            )),
            Err(e) if e.to_string().contains("no such table") => Err(JournalError::NotAJournal(
                "no journal_meta table".to_string(),
            )),
            Err(e) => Err(JournalError::Sql(e)),
        }
    }

    /// The journal file path this handle was opened with.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Verify the durability profile actually took effect on the live connection.
    async fn verify_durability_profile(&self) -> Result<(), JournalError> {
        let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&self.pool)
            .await?;
        if mode != DURABILITY_JOURNAL_MODE {
            return Err(JournalError::NotAJournal(format!(
                "journal_mode is `{mode}`, expected `{DURABILITY_JOURNAL_MODE}`"
            )));
        }
        let synchronous: i64 = sqlx::query_scalar("PRAGMA synchronous")
            .fetch_one(&self.pool)
            .await?;
        if synchronous != SQLITE_SYNCHRONOUS_FULL {
            return Err(JournalError::NotAJournal(format!(
                "synchronous is {synchronous}, expected {SQLITE_SYNCHRONOUS_FULL} (FULL)"
            )));
        }
        Ok(())
    }

    /// The one place a status change happens: validate the move against the core
    /// machine, then write the new status, optional evidence columns, and the
    /// before/after transition row in ONE transaction. Nothing else mutates `status`.
    async fn apply_transition(
        &self,
        attempt_id: &str,
        transition: ProviderAttemptTransition,
        provider_request_id: Option<&str>,
        evidence: Option<&Value>,
        at: UtcTimestamp,
    ) -> Result<ProviderAttemptState, JournalError> {
        self.apply_transition_emitting(
            attempt_id,
            transition,
            provider_request_id,
            evidence,
            None,
            at,
        )
        .await
    }

    /// [`Journal::apply_transition`], with the outgoing event the transition
    /// produced written inside the same transaction (`SIGNOFF-REPAIR.4.4.4.1`).
    /// A plain INSERT, not the idempotent one [`Journal::record_outgoing_event`]
    /// uses: the id is freshly minted for this result, so a collision is a defect,
    /// and it must undo the transition rather than leave it without its event.
    async fn apply_transition_emitting(
        &self,
        attempt_id: &str,
        transition: ProviderAttemptTransition,
        provider_request_id: Option<&str>,
        evidence: Option<&Value>,
        event: Option<&ResultEvent>,
        at: UtcTimestamp,
    ) -> Result<ProviderAttemptState, JournalError> {
        let mut tx = self.pool.begin().await?;

        let next = transition::write(
            &mut tx,
            transition::Change {
                attempt_id,
                transition,
                provider_request_id,
                evidence,
                event: event.map(|event| (event, crate::channel::CHANNEL_VERSION)),
                at,
            },
        )
        .await?;

        tx.commit().await?;
        Ok(next)
    }

    /// Persist a received command (idempotent by command id — transport redelivery
    /// records the same row and reports [`CommandRecorded::already_known`]).
    pub async fn record_command(
        &self,
        cmd: &CommandInput<'_>,
        at: UtcTimestamp,
    ) -> Result<CommandRecorded, JournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let recorded = retry_admission::record(&mut tx, cmd, at).await?;
        tx.commit().await?;
        Ok(recorded)
    }

    /// Read the recorded delivery and its local operation, if one exists.
    pub async fn inspect_command(
        &self,
        command_id: &str,
    ) -> Result<CommandInspection, JournalError> {
        sqlx::query_as(
            "SELECT c.command_id, c.tenant_id, c.thread_id, c.server_cursor, c.received_at, \
                    o.operation_id \
             FROM commands c LEFT JOIN operations o ON o.command_id = c.command_id \
             WHERE c.command_id = ?",
        )
        .bind(command_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| JournalError::NotFound {
            what: "command",
            id: command_id.to_owned(),
        })
    }

    /// Observe an authenticated channel high-water mark before journaling its
    /// replay batch. This establishes conservative legacy floors, never credit.
    pub async fn establish_legacy_retry_floor(
        &self,
        server_high_water: i64,
        at: UtcTimestamp,
    ) -> Result<u64, JournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let recorded =
            retry_admission::establish_legacy_floor(&mut tx, server_high_water, at).await?;
        tx.commit().await?;
        Ok(recorded)
    }

    /// Read cached admission and its remaining attempt count from one database
    /// snapshot. Cursor observations, not estimated cross-clock dates, define
    /// which completed pre-dispatch refusals a later admission retired.
    pub async fn retry_context(
        &self,
        command_id: &str,
        operation_id: Option<&str>,
    ) -> Result<(Option<reasonbraid_core::CachedDecision>, usize), JournalError> {
        let mut tx = self.pool.begin().await?;
        let decision = cached_admission::read(&mut tx, command_id).await?;
        let attempts = match operation_id {
            Some(operation) => retry_admission::count(&mut tx, command_id, operation).await?,
            None => 0,
        };
        tx.commit().await?;
        Ok((decision, attempts))
    }

    /// The local operation for a command, created exactly once: `command_id` is UNIQUE
    /// in `operations`, so a duplicated command never creates a second local
    /// operation (`KICKOFF.md` WP3 acceptance).
    pub async fn ensure_operation(
        &self,
        command_id: &str,
        at: UtcTimestamp,
    ) -> Result<OperationRecorded, JournalError> {
        let exists: Option<String> =
            sqlx::query_scalar("SELECT command_id FROM commands WHERE command_id = ?")
                .bind(command_id)
                .fetch_optional(&self.pool)
                .await?;
        if exists.is_none() {
            return Err(JournalError::NotFound {
                what: "command",
                id: command_id.to_string(),
            });
        }

        if let Some(operation_id) = sqlx::query_scalar::<_, String>(
            "SELECT operation_id FROM operations WHERE command_id = ?",
        )
        .bind(command_id)
        .fetch_optional(&self.pool)
        .await?
        {
            return Ok(OperationRecorded {
                operation_id,
                created: false,
            });
        }

        let operation_id = format!("op_{}", Uuid::now_v7());
        let res = sqlx::query(
            "INSERT OR IGNORE INTO operations (operation_id, command_id, created_at) \
             VALUES (?, ?, ?)",
        )
        .bind(&operation_id)
        .bind(command_id)
        .bind(at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            // Lost a race to another writer: the existing row is authoritative.
            let winner: String =
                sqlx::query_scalar("SELECT operation_id FROM operations WHERE command_id = ?")
                    .bind(command_id)
                    .fetch_one(&self.pool)
                    .await?;
            return Ok(OperationRecorded {
                operation_id: winner,
                created: false,
            });
        }
        Ok(OperationRecorded {
            operation_id,
            created: true,
        })
    }

    /// Register an attempt in `prepared` — before any dispatch boundary.
    pub async fn prepare_attempt(
        &self,
        attempt_id: &str,
        operation_id: &str,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        let mut conn = self.pool.acquire().await?;
        attempt_prepare::write(&mut conn, attempt_id, operation_id, at).await
    }

    /// THE dispatch boundary record: `prepared → dispatched`, committed BEFORE the
    /// caller invokes the adapter. `provider_request_id` is recorded here when known
    /// (the proof handle a later status lookup needs). After this returns, a crash
    /// means the dispatch *may* have happened — recovery reports `outcome_unknown`.
    pub async fn record_dispatch(
        &self,
        attempt_id: &str,
        provider_request_id: Option<&str>,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        self.apply_transition(
            attempt_id,
            ProviderAttemptTransition::Dispatch,
            provider_request_id,
            None,
            at,
        )
        .await?;
        Ok(())
    }

    /// A deterministic failure BEFORE the dispatch boundary was crossed.
    pub async fn record_failed_before_dispatch(
        &self,
        attempt_id: &str,
        reason: Option<&str>,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        let evidence = reason.map(|r| serde_json::json!({ "failure_reason": r }));
        self.apply_transition(
            attempt_id,
            ProviderAttemptTransition::FailBeforeDispatch,
            None,
            evidence.as_ref(),
            at,
        )
        .await?;
        Ok(())
    }

    /// A proven successful result (the adapter returned it definitively).
    pub async fn record_completed(
        &self,
        attempt_id: &str,
        result: Option<&Value>,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        self.apply_transition(
            attempt_id,
            ProviderAttemptTransition::Complete,
            None,
            result,
            at,
        )
        .await?;
        Ok(())
    }

    /// [`Journal::record_completed`] and the result event it produced, in ONE
    /// transaction (`SIGNOFF-REPAIR.4.4.4.1`), from `dispatched` (a runtime answer)
    /// or from `outcome_unknown` (a status-lookup proof). Written as two, a death
    /// between them left an attempt `completed` with no event: nothing reported it,
    /// the retry gate refused it as terminal, and the paid result was gone.
    /// Written as one, the event is pending the instant the attempt is complete,
    /// and the next reconcile re-emits it with this id.
    pub async fn record_completed_with_event(
        &self,
        attempt_id: &str,
        result: Option<&Value>,
        event: &ResultEvent,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        self.apply_transition_emitting(
            attempt_id,
            ProviderAttemptTransition::Complete,
            None,
            result,
            Some(event),
            at,
        )
        .await?;
        Ok(())
    }

    /// A proven failure (a definitive provider rejection at runtime) — never a guess.
    pub async fn record_failed_known(
        &self,
        attempt_id: &str,
        failure: Option<&Value>,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        self.apply_transition(
            attempt_id,
            ProviderAttemptTransition::FailKnown,
            None,
            failure,
            at,
        )
        .await?;
        Ok(())
    }

    /// A known failure and its outgoing receipt, committed together. Valid from
    /// `dispatched` or `outcome_unknown`, with the same evidence/state checks as
    /// [`Journal::record_failed_known`]. An event collision undoes the terminal
    /// transition, so no failure can strand its receipt between two commits.
    pub async fn record_failed_known_with_event(
        &self,
        attempt_id: &str,
        failure: Option<&Value>,
        event: &ResultEvent,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        self.apply_transition_emitting(
            attempt_id,
            ProviderAttemptTransition::FailKnown,
            None,
            failure,
            Some(event),
            at,
        )
        .await?;
        Ok(())
    }

    /// The result of the attempt is indeterminate (e.g. a timeout after dispatch):
    /// the journal records the honest `outcome_unknown` instead of guessing.
    pub async fn record_outcome_unknown(
        &self,
        attempt_id: &str,
        reason: Option<&str>,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        let evidence = reason.map(|r| serde_json::json!({ "reason": r }));
        self.apply_transition(
            attempt_id,
            ProviderAttemptTransition::MarkOutcomeUnknown,
            None,
            evidence.as_ref(),
            at,
        )
        .await?;
        Ok(())
    }

    /// Record the provider's request id for an attempt — the proof handle a later
    /// status lookup needs (`§11.3`). It arrives with the dispatch acknowledgement,
    /// which follows the boundary record, so it is attached afterwards; the FIRST id
    /// recorded wins (provider request ids are stable for one attempt).
    pub async fn attach_provider_request_id(
        &self,
        attempt_id: &str,
        provider_request_id: &str,
    ) -> Result<(), JournalError> {
        let res = sqlx::query(
            "UPDATE attempts SET provider_request_id = COALESCE(provider_request_id, ?) \
             WHERE attempt_id = ?",
        )
        .bind(provider_request_id)
        .bind(attempt_id)
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(JournalError::NotFound {
                what: "attempt",
                id: attempt_id.to_string(),
            });
        }
        Ok(())
    }

    /// The ONLY way an ambiguous attempt leaves `outcome_unknown` with a result: it
    /// was PROVED — by the adapter (a definitive runtime answer or a provider
    /// status-lookup hit, §11.3) or by an operator's adjudication carried as a
    /// handshake directive (`SIGNOFF-REPAIR.4.4.1`). Land on the proven terminal
    /// state with the evidence attached.
    pub async fn prove_result(
        &self,
        attempt_id: &str,
        status: ProvenStatus,
        provider_request_id: Option<&str>,
        evidence: Option<&Value>,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        let transition = match status {
            ProvenStatus::Completed => ProviderAttemptTransition::Complete,
            ProvenStatus::FailedKnown => ProviderAttemptTransition::FailKnown,
        };
        self.apply_transition(attempt_id, transition, provider_request_id, evidence, at)
            .await?;
        Ok(())
    }

    /// An authorized adjudication of an ambiguous attempt: `outcome_unknown →
    /// reconciled` (terminal). The machine refuses to reconcile anything else.
    pub async fn reconcile(&self, attempt_id: &str, at: UtcTimestamp) -> Result<(), JournalError> {
        self.reconcile_with_evidence(attempt_id, None, at).await
    }

    /// [`Journal::reconcile`] with the adjudication's evidence attached — the
    /// server's receipt for the attempt's own result (`SIGNOFF-REPAIR.4.4.1`).
    pub async fn reconcile_with_evidence(
        &self,
        attempt_id: &str,
        evidence: Option<&Value>,
        at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        self.apply_transition(
            attempt_id,
            ProviderAttemptTransition::Reconcile,
            None,
            evidence,
            at,
        )
        .await?;
        Ok(())
    }

    /// Crash recovery: reclassify every attempt still `dispatched` (the boundary was
    /// durably crossed with no recorded result) as `outcome_unknown`, and report every
    /// `prepared` attempt as `safe_to_redeliver` (unchanged — the boundary was never
    /// crossed). Idempotent: a second run has nothing left to reclassify.
    pub async fn recover(&self, at: UtcTimestamp) -> Result<RecoveryReport, JournalError> {
        let safe_to_redeliver = self
            .attempts_where("status = 'prepared'", "created_at")
            .await?;

        let dispatched = sqlx::query_scalar::<_, String>(
            "SELECT attempt_id FROM attempts WHERE status = 'dispatched'",
        )
        .fetch_all(&self.pool)
        .await?;
        for attempt_id in dispatched {
            self.apply_transition(
                &attempt_id,
                ProviderAttemptTransition::MarkOutcomeUnknown,
                None,
                Some(&serde_json::json!({ "reason": "crash recovery: dispatched with no recorded result" })),
                at,
            )
            .await?;
        }
        let now_ambiguous = self
            .attempts_where("status = 'outcome_unknown'", "updated_at")
            .await?;
        Ok(RecoveryReport {
            safe_to_redeliver,
            now_ambiguous,
        })
    }

    /// Record an event the node emitted toward the control plane (idempotent by
    /// event id — an exact operation/body replay records nothing new and keeps
    /// its original channel context/time. A conflicting replay is an error.
    pub async fn record_outgoing_event(
        &self,
        event_id: &str,
        operation_id: &str,
        payload: &Value,
        at: UtcTimestamp,
    ) -> Result<CommandRecorded, JournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let exists: Option<String> =
            sqlx::query_scalar("SELECT operation_id FROM operations WHERE operation_id = ?")
                .bind(operation_id)
                .fetch_optional(&mut *tx)
                .await?;
        if exists.is_none() {
            return Err(JournalError::NotFound {
                what: "operation",
                id: operation_id.to_string(),
            });
        }
        let res = sqlx::query(
            "INSERT INTO outgoing_events (event_id, operation_id, payload, emitted_at, channel_version) \
             VALUES (?, ?, ?, ?, ?) ON CONFLICT(event_id) DO NOTHING",
        )
        .bind(event_id)
        .bind(operation_id)
        .bind(payload)
        .bind(at.to_rfc3339())
        .bind(i64::from(crate::channel::CHANNEL_VERSION))
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            let (saved_operation, saved_payload): (String, String) =
                sqlx::query_as("SELECT operation_id,payload FROM outgoing_events WHERE event_id=?")
                    .bind(event_id)
                    .fetch_one(&mut *tx)
                    .await?;
            let saved_payload: Value = serde_json::from_str(&saved_payload).map_err(|error| {
                JournalError::CorruptState {
                    key: "outgoing event payload",
                    value: error.to_string(),
                }
            })?;
            if saved_operation != operation_id || saved_payload != *payload {
                return Err(JournalError::EventConflict {
                    event_id: event_id.to_owned(),
                });
            }
        }
        tx.commit().await?;
        Ok(CommandRecorded {
            already_known: res.rows_affected() == 0,
        })
    }

    /// Recover one missing receipt for an already-known terminal failure.
    /// Dedup includes acknowledged/refused receipts, so restart never invents
    /// a new id after a terminal delivery. No attempt/history/time is rewritten.
    pub(crate) async fn record_recovered_failure_event(
        &self,
        attempt_id: &str,
        operation_id: &str,
        event: &ResultEvent,
        at: UtcTimestamp,
    ) -> Result<bool, JournalError> {
        let mut tx = self.pool.begin().await?;
        let status: Option<String> = sqlx::query_scalar(
            "SELECT status FROM attempts WHERE attempt_id = ? AND operation_id = ?",
        )
        .bind(attempt_id)
        .bind(operation_id)
        .fetch_optional(&mut *tx)
        .await?;
        if status.as_deref() != Some("failed_known") {
            return Err(JournalError::ConcurrentChange {
                what: "failed_known attempt",
                id: attempt_id.to_owned(),
            });
        }
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM outgoing_events \
             WHERE operation_id = ? AND json_extract(payload, '$.kind') = 'work_failed' \
               AND json_extract(payload, '$.attempt_id') = ?)",
        )
        .bind(operation_id)
        .bind(attempt_id)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            tx.commit().await?;
            return Ok(false);
        }
        // A fresh event collision must fail; never silently lose the receipt.
        sqlx::query(
            "INSERT INTO outgoing_events (event_id, operation_id, payload, emitted_at, channel_version) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&event.event_id)
        .bind(operation_id)
        .bind(&event.payload)
        .bind(at.to_rfc3339())
        .bind(i64::from(crate::channel::CHANNEL_VERSION))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Record the server's refusal of an emitted work result (`SIGNOFF-REPAIR.4.4.2`),
    /// as its receipt reported it. Written once: a second report of the same
    /// event's refusal leaves the first.
    pub async fn record_event_refusal(
        &self,
        event_id: &str,
        code: &str,
        message: &str,
    ) -> Result<(), JournalError> {
        let refusal = serde_json::json!({ "code": code, "message": message });
        let res = sqlx::query(
            "UPDATE outgoing_events SET refusal = ? WHERE event_id = ? AND refusal IS NULL",
        )
        .bind(refusal.to_string())
        .bind(event_id)
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            let exists: Option<String> =
                sqlx::query_scalar("SELECT event_id FROM outgoing_events WHERE event_id = ?")
                    .bind(event_id)
                    .fetch_optional(&self.pool)
                    .await?;
            if exists.is_none() {
                return Err(JournalError::NotFound {
                    what: "event",
                    id: event_id.to_string(),
                });
            }
        }
        Ok(())
    }

    /// Every emitted event the server refused, oldest first: `(event_id,
    /// operation_id, refusal JSON)` (`SIGNOFF-REPAIR.4.4.2`).
    pub async fn event_refusals(&self) -> Result<Vec<(String, String, String)>, JournalError> {
        Ok(sqlx::query_as(
            "SELECT event_id, operation_id, refusal FROM outgoing_events \
             WHERE refusal IS NOT NULL ORDER BY emitted_at, event_id",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    /// Mark an emitted event acknowledged with the server cursor at acknowledgement.
    /// Returns `true` when THIS call set the acknowledgement (idempotent on redelivery).
    pub async fn acknowledge_event(
        &self,
        event_id: &str,
        ack_cursor: &str,
        at: UtcTimestamp,
    ) -> Result<bool, JournalError> {
        let res = sqlx::query(
            "UPDATE outgoing_events SET acked_at = ?, ack_cursor = ? \
             WHERE event_id = ? AND acked_at IS NULL",
        )
        .bind(at.to_rfc3339())
        .bind(ack_cursor)
        .bind(event_id)
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 1 {
            return Ok(true);
        }
        let exists: Option<String> =
            sqlx::query_scalar("SELECT event_id FROM outgoing_events WHERE event_id = ?")
                .bind(event_id)
                .fetch_optional(&self.pool)
                .await?;
        if exists.is_none() {
            return Err(JournalError::NotFound {
                what: "event",
                id: event_id.to_string(),
            });
        }
        Ok(false)
    }

    /// In-flight attempts: `prepared` (boundary not crossed) and `dispatched`
    /// (boundary crossed, result not yet recorded) — the "pending" inspection view.
    pub async fn pending_attempts(&self) -> Result<Vec<AttemptSummary>, JournalError> {
        self.attempts_where("status IN ('prepared', 'dispatched')", "created_at")
            .await
    }

    /// Ambiguous attempts awaiting proof or adjudication.
    pub async fn ambiguous_attempts(&self) -> Result<Vec<AttemptSummary>, JournalError> {
        self.attempts_where("status = 'outcome_unknown'", "updated_at")
            .await
    }

    /// One attempt row by id, in any status (the supervisor's tests and operators use
    /// it to see the attached provider handle on a TERMINAL attempt).
    pub async fn attempt_summary(&self, attempt_id: &str) -> Result<AttemptSummary, JournalError> {
        Self::read_attempt_summary(&self.pool, attempt_id).await
    }

    async fn read_attempt_summary<'e>(
        executor: impl Executor<'e, Database = Sqlite>,
        attempt_id: &str,
    ) -> Result<AttemptSummary, JournalError> {
        sqlx::query_as(
            "SELECT attempt_id, operation_id, status, provider_request_id, evidence, updated_at \
             FROM attempts WHERE attempt_id = ?",
        )
        .bind(attempt_id)
        .fetch_one(executor)
        .await
        .map_err(|error| match error {
            sqlx::Error::RowNotFound => JournalError::NotFound {
                what: "attempt",
                id: attempt_id.to_string(),
            },
            other => JournalError::Sql(other),
        })
    }

    /// The before/after boundary ledger of one attempt, in order.
    pub async fn attempt_history(
        &self,
        attempt_id: &str,
    ) -> Result<Vec<TransitionRow>, JournalError> {
        Self::read_attempt_history(&self.pool, attempt_id).await
    }

    async fn read_attempt_history<'e>(
        executor: impl Executor<'e, Database = Sqlite>,
        attempt_id: &str,
    ) -> Result<Vec<TransitionRow>, JournalError> {
        Ok(sqlx::query_as(
            "SELECT seq, from_status, to_status, at FROM attempt_transitions \
             WHERE attempt_id = ? ORDER BY seq",
        )
        .bind(attempt_id)
        .fetch_all(executor)
        .await?)
    }

    /// Read one attempt in any state with its history from the same snapshot.
    pub async fn inspect_attempt(
        &self,
        attempt_id: &str,
    ) -> Result<AttemptInspection, JournalError> {
        let mut snapshot = self.pool.begin().await?;
        let attempt = Self::read_attempt_summary(&mut *snapshot, attempt_id).await?;
        let transitions = Self::read_attempt_history(&mut *snapshot, attempt_id).await?;
        snapshot.commit().await?;
        Ok(AttemptInspection {
            attempt,
            transitions,
        })
    }

    /// Read the ambiguous-attempt listing and its histories in one snapshot.
    pub async fn inspect_ambiguous_attempts(&self) -> Result<Vec<AttemptInspection>, JournalError> {
        let mut snapshot = self.pool.begin().await?;
        let attempts =
            Self::read_attempts_where(&mut *snapshot, "status = 'outcome_unknown'", "updated_at")
                .await?;
        let mut inspections = Vec::with_capacity(attempts.len());
        for attempt in attempts {
            let transitions =
                Self::read_attempt_history(&mut *snapshot, &attempt.attempt_id).await?;
            inspections.push(AttemptInspection {
                attempt,
                transitions,
            });
        }
        snapshot.commit().await?;
        Ok(inspections)
    }

    /// Outgoing events the server has not acknowledged yet, with their bodies — the
    /// reconnect path re-emits these with their ORIGINAL ids (`ROADMAP.md` §17.4 step 5).
    pub async fn pending_events(&self) -> Result<Vec<EventSummary>, JournalError> {
        let rows = sqlx::query_as::<_, OutgoingEventRow>(
            "SELECT event_id, operation_id, emitted_at, payload, channel_version FROM outgoing_events \
             WHERE acked_at IS NULL ORDER BY emitted_at",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(event_summary).collect()
    }

    /// ALL outgoing events, acknowledged or not, oldest first (`PHASE-0.6.2`) —
    /// the evidence surface a node's emissions are inspected from, and the source
    /// of the ORIGINAL ids a duplicate-transport demonstration re-sends.
    pub async fn emitted_events(&self) -> Result<Vec<EventSummary>, JournalError> {
        let rows = sqlx::query_as::<_, OutgoingEventRow>(
            "SELECT event_id, operation_id, emitted_at, payload, channel_version FROM outgoing_events \
             ORDER BY emitted_at",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(event_summary).collect()
    }

    /// One original emission with its immutable body, operation, time and writer
    /// channel context, whether pending or already acknowledged.
    pub async fn outgoing_event(&self, event_id: &str) -> Result<EventSummary, JournalError> {
        let row = sqlx::query_as::<_, OutgoingEventRow>(
            "SELECT event_id,operation_id,emitted_at,payload,channel_version \
             FROM outgoing_events WHERE event_id=?",
        )
        .bind(event_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| JournalError::NotFound {
            what: "event",
            id: event_id.to_owned(),
        })?;
        event_summary(row)
    }

    /// The node's acknowledgement cursor: the highest server command cursor the node has
    /// durably recorded (0 on a fresh journal). Reported in the reconnect handshake;
    /// the server replays everything after it and this journal deduplicates.
    pub async fn last_acked_cursor(&self) -> Result<i64, JournalError> {
        let value: Option<String> =
            sqlx::query_scalar("SELECT value FROM channel_state WHERE key = 'last_acked_cursor'")
                .fetch_optional(&self.pool)
                .await?;
        match value {
            None => Ok(0),
            Some(v) => v.parse::<i64>().map_err(|_| JournalError::CorruptState {
                key: "last_acked_cursor",
                value: v,
            }),
        }
    }

    /// Record the node's acknowledgement cursor (idempotent overwrite).
    pub async fn set_last_acked_cursor(&self, cursor: i64) -> Result<(), JournalError> {
        sqlx::query(
            "INSERT INTO channel_state (key, value) VALUES ('last_acked_cursor', ?) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )
        .bind(cursor.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// ONE tenant's revocation epoch as of the LATEST handshake/poll that
    /// carried it (`.1.5.2`, ADR-008; per tenant since
    /// `SIGNOFF-REPAIR.5.3.5.3.2`): the freshness reference a cached admission
    /// decision for THAT tenant's command is evaluated against at the dispatch
    /// boundary. `None` until a response names the tenant — and a gate with no
    /// reference for a command's tenant fails closed, because the cache cannot
    /// be validated against another tenant's epoch.
    pub async fn revocation_epoch_for(&self, tenant_id: &str) -> Result<Option<i64>, JournalError> {
        Ok(
            sqlx::query_scalar("SELECT epoch FROM tenant_epochs WHERE tenant_id = ?")
                .bind(tenant_id)
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// Adopt the epochs a handshake/poll carried as the COMPLETE set of tenants
    /// this node may act for (`SIGNOFF-REPAIR.5.3.6`), in one transaction: a
    /// tenant the response does not name is REMOVED, so a command of a tenant
    /// the node no longer serves — its origin binding's agreement ended — has
    /// no reference and is refused at the dispatch gate.
    pub async fn set_revocation_epochs(
        &self,
        epochs: &std::collections::BTreeMap<String, i64>,
    ) -> Result<(), JournalError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM tenant_epochs")
            .execute(&mut *tx)
            .await?;
        for (tenant_id, epoch) in epochs {
            sqlx::query(
                "INSERT INTO tenant_epochs (tenant_id, epoch) VALUES (?, ?) \
                 ON CONFLICT (tenant_id) DO UPDATE SET epoch = excluded.epoch",
            )
            .bind(tenant_id)
            .bind(epoch)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Adopt a set of ONE tenant — [`Self::set_revocation_epochs`] with a
    /// single entry, so every other tenant's epoch is removed.
    pub async fn set_revocation_epoch_for(
        &self,
        tenant_id: &str,
        epoch: i64,
    ) -> Result<(), JournalError> {
        self.set_revocation_epochs(&std::collections::BTreeMap::from([(
            tenant_id.to_string(),
            epoch,
        )]))
        .await
    }

    /// How far the SERVER's clock is ahead of this node's, in milliseconds
    /// (`SIGNOFF-REPAIR.3.4.3.1.2`). Measured on each handshake/poll and stored
    /// beside the revocation epoch, because both are facts the node learns from
    /// the server and evaluates local decisions against.
    ///
    /// `None` before any handshake. Clock conversion defaults to zero in that
    /// case; cached admission still independently requires a tenant epoch.
    pub async fn clock_offset_ms(&self) -> Result<Option<i64>, JournalError> {
        let value: Option<String> =
            sqlx::query_scalar("SELECT value FROM channel_state WHERE key = 'clock_offset_ms'")
                .fetch_optional(&self.pool)
                .await?;
        match value {
            None => Ok(None),
            Some(v) => v
                .parse::<i64>()
                .map(Some)
                .map_err(|_| JournalError::CorruptState {
                    key: "clock_offset_ms",
                    value: v,
                }),
        }
    }

    /// Read one checked clock snapshot, defaulting a missing offset to zero.
    ///
    /// Unrepresentable durations or conversions refuse with
    /// [`JournalError::CorruptState`] rather than unwinding or assuming zero.
    pub async fn clock_correction(&self) -> Result<ClockCorrection, JournalError> {
        ClockCorrection::from_offset_ms(self.clock_offset_ms().await?.unwrap_or(0))
    }

    /// Record the offset measured against `server_time`, and REPORT a large one.
    ///
    /// ⚠️ The offset is what the node has instead of a trusted clock, and a
    /// large value is the only signal that this node's clock disagrees with the
    /// server's — `.3.4.3.1`'s census found nothing anywhere reported that. It
    /// is logged rather than refused: a node whose clock is wrong must still be
    /// able to work, and the correction is what makes that safe.
    /// `sent_at`/`received_at` bracket the request, and the offset is measured
    /// against their MIDPOINT — the standard estimate. Measuring against either
    /// end alone biases the result by a whole request leg: the send instant
    /// overstates how far ahead the server is by the full round trip, the
    /// receipt instant understates it by the response leg.
    pub async fn record_server_time(
        &self,
        server_time: UtcTimestamp,
        sent_at: UtcTimestamp,
        received_at: UtcTimestamp,
    ) -> Result<(), JournalError> {
        let midpoint =
            sent_at
                .checked_midpoint(received_at)
                .ok_or_else(|| JournalError::CorruptState {
                    key: "clock_offset_ms",
                    value: "measurement midpoint outside the supported UTC range".to_owned(),
                })?;
        let offset_ms = server_time.signed_millis_since(midpoint);
        if offset_ms.abs() >= CLOCK_DISAGREEMENT_REPORT_MS {
            eprintln!(
                "node: this clock disagrees with the server's by {offset_ms} ms \
                 (server {server_time}, local {midpoint}); server instants are \
                 evaluated through that offset"
            );
        }
        sqlx::query(
            "INSERT INTO channel_state (key, value) VALUES ('clock_offset_ms', ?) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )
        .bind(offset_ms.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The cached ADMISSION decision for one command (`.1.5.2`, ADR-008) — the
    /// server's decision metadata journaled with the delivery. `None` when the
    /// command carries no decision (pre-0003 row or plain traffic): the dispatch
    /// boundary treats that as fail-closed. The cached kind is always `Allow`
    /// (the server only DELIVERS allowed work; a re-ask denial is journaled as a
    /// refusal, not a cached row).
    pub async fn cached_decision(
        &self,
        command_id: &str,
    ) -> Result<Option<reasonbraid_core::CachedDecision>, JournalError> {
        let mut conn = self.pool.acquire().await?;
        cached_admission::read(&mut conn, command_id).await
    }

    /// The local operations that have not reached a terminal state (no attempt yet, or
    /// every attempt still in flight/ambiguous) — the "pending local operation IDs" the
    /// reconnect handshake reports (`§17.4` step 2).
    pub async fn pending_operations(&self) -> Result<Vec<String>, JournalError> {
        let rows = sqlx::query_scalar::<_, String>(
            "SELECT operation_id FROM operations \
             WHERE operation_id NOT IN ( \
                 SELECT operation_id FROM attempts \
                 WHERE status IN ('completed', 'failed_known', 'failed_before_dispatch', 'reconciled') \
             ) \
             ORDER BY created_at",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    /// All local operation ids, oldest first (an inspection/assertion surface).
    pub async fn operation_ids(&self) -> Result<Vec<String>, JournalError> {
        let rows = sqlx::query_scalar::<_, String>(
            "SELECT operation_id FROM operations ORDER BY created_at",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    /// The thread-work items this journal holds (`PHASE-0.6.2`): every command whose
    /// payload declares a work kind, joined with its local operation and the latest
    /// attempt status. Non-work commands (plain WP3 channel traffic) are excluded.
    pub async fn work_items(&self) -> Result<Vec<WorkItem>, JournalError> {
        let rows = sqlx::query_as::<
            _,
            (
                String,
                String,
                String,
                String,
                Option<String>,
                Option<String>,
                Option<String>,
            ),
        >(
            // Both subqueries order identically, with the same tiebreak, so the
            // status and the id always describe ONE attempt.
            "SELECT c.command_id, c.tenant_id, c.thread_id, c.payload, o.operation_id, \
                    (SELECT a.status FROM attempts a \
                     WHERE a.operation_id = o.operation_id \
                     ORDER BY a.updated_at DESC, a.rowid DESC LIMIT 1), \
                    (SELECT a.attempt_id FROM attempts a \
                     WHERE a.operation_id = o.operation_id \
                     ORDER BY a.updated_at DESC, a.rowid DESC LIMIT 1) \
             FROM commands c LEFT JOIN operations o ON o.command_id = c.command_id \
             ORDER BY c.received_at",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut items = Vec::new();
        for (
            command_id,
            tenant_id,
            thread_id,
            payload,
            operation_id,
            latest_attempt_status,
            latest_attempt_id,
        ) in rows
        {
            let value: Value =
                serde_json::from_str(&payload).map_err(|e| JournalError::CorruptState {
                    key: "command payload",
                    value: e.to_string(),
                })?;
            match value.get("kind").and_then(|v| v.as_str()) {
                Some("contribute") | Some("revise") => {}
                _ => continue, // plain channel command — not thread work
            }
            items.push(WorkItem {
                command_id,
                tenant_id,
                thread_id,
                payload,
                operation_id,
                latest_attempt_status,
                latest_attempt_id,
            });
        }
        Ok(items)
    }

    /// Mark a locally-emitted event acknowledged because the SERVER reports holding it
    /// (the `known_events` handshake path: the server accepted the event, the ack was
    /// lost). Only a pending event with the matching ids is marked; anything else is a
    /// no-op — never an overwrite.
    pub async fn acknowledge_known_event(
        &self,
        operation_id: &str,
        event_id: &str,
        ack_cursor: i64,
        at: UtcTimestamp,
    ) -> Result<bool, JournalError> {
        let res = sqlx::query(
            "UPDATE outgoing_events SET acked_at = ?, ack_cursor = ? \
             WHERE operation_id = ? AND event_id = ? AND acked_at IS NULL",
        )
        .bind(at.to_rfc3339())
        .bind(ack_cursor.to_string())
        .bind(operation_id)
        .bind(event_id)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected() == 1)
    }

    async fn attempts_where(
        &self,
        where_clause: &str,
        order_by: &str,
    ) -> Result<Vec<AttemptSummary>, JournalError> {
        Self::read_attempts_where(&self.pool, where_clause, order_by).await
    }

    async fn read_attempts_where<'e>(
        executor: impl Executor<'e, Database = Sqlite>,
        where_clause: &str,
        order_by: &str,
    ) -> Result<Vec<AttemptSummary>, JournalError> {
        let sql = format!(
            "SELECT attempt_id, operation_id, status, provider_request_id, evidence, updated_at \
             FROM attempts WHERE {where_clause} ORDER BY {order_by}"
        );
        Ok(sqlx::query_as(&sql).fetch_all(executor).await?)
    }

    /// Every attempt of one operation, oldest first — the inspection surface the
    /// `.1.5.2` refusal tests (and operators) read the dispatch-boundary verdict
    /// from (a refused cached decision is a `failed_before_dispatch` with the
    /// staleness in its evidence).
    pub async fn attempts_for_operation(
        &self,
        operation_id: &str,
    ) -> Result<Vec<AttemptSummary>, JournalError> {
        Self::read_operation_attempts(&self.pool, operation_id).await
    }

    async fn read_operation_attempts<'e>(
        executor: impl Executor<'e, Database = Sqlite>,
        operation_id: &str,
    ) -> Result<Vec<AttemptSummary>, JournalError> {
        Ok(sqlx::query_as(
            "SELECT attempt_id, operation_id, status, provider_request_id, evidence, updated_at \
             FROM attempts WHERE operation_id = ? ORDER BY created_at",
        )
        .bind(operation_id)
        .fetch_all(executor)
        .await?)
    }

    /// Read one local operation and its attempts from the same snapshot.
    pub async fn inspect_operation(
        &self,
        operation_id: &str,
    ) -> Result<OperationInspection, JournalError> {
        let mut snapshot = self.pool.begin().await?;
        let (command_id, created_at) =
            sqlx::query_as("SELECT command_id, created_at FROM operations WHERE operation_id = ?")
                .bind(operation_id)
                .fetch_optional(&mut *snapshot)
                .await?
                .ok_or_else(|| JournalError::NotFound {
                    what: "operation",
                    id: operation_id.to_owned(),
                })?;
        let attempts = Self::read_operation_attempts(&mut *snapshot, operation_id).await?;
        snapshot.commit().await?;
        Ok(OperationInspection {
            operation_id: operation_id.to_owned(),
            command_id,
            created_at,
            attempts,
        })
    }

    /// A pending or accepted known-failure report already owns this operation's
    /// terminal delivery. A recorded permanent refusal permits the dead-letter
    /// fallback, without ever dispatching the provider again.
    pub async fn has_failure_report(&self, operation_id: &str) -> Result<bool, JournalError> {
        let found: Option<String> = sqlx::query_scalar(
            "SELECT event_id FROM outgoing_events \
             WHERE operation_id = ? AND json_extract(payload, '$.kind') = 'work_failed' \
             AND refusal IS NULL LIMIT 1",
        )
        .bind(operation_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(found.is_some())
    }

    /// Has the operation already reported a dead letter (`.2.4`)? The dedup
    /// rides the durable outgoing-event journal: the report is emitted ONCE
    /// per operation, and a transport failure re-emits with the original id.
    pub async fn has_dead_letter(&self, operation_id: &str) -> Result<bool, JournalError> {
        let found: Option<String> = sqlx::query_scalar(
            "SELECT event_id FROM outgoing_events \
             WHERE operation_id = ? AND json_extract(payload, '$.kind') = 'work_dead_lettered' \
             LIMIT 1",
        )
        .bind(operation_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(found.is_some())
    }

    /// Inspectable health: the recorded durability profile, live connection settings,
    /// the schema version, and a `quick_check` integrity result.
    pub async fn health(&self) -> Result<JournalHealth, JournalError> {
        let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&self.pool)
            .await?;
        let synchronous: String = sqlx::query_scalar(
            "SELECT value FROM journal_meta WHERE key = 'durability_synchronous'",
        )
        .fetch_one(&self.pool)
        .await?;
        let foreign_keys: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(&self.pool)
            .await?;
        let busy_timeout_ms: i64 = sqlx::query_scalar("PRAGMA busy_timeout")
            .fetch_one(&self.pool)
            .await?;
        let user_version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&self.pool)
            .await?;
        let quick_check: String = sqlx::query_scalar("PRAGMA quick_check")
            .fetch_one(&self.pool)
            .await?;
        Ok(JournalHealth {
            journal_mode,
            synchronous,
            foreign_keys,
            busy_timeout_ms,
            user_version,
            quick_check,
        })
    }

    /// Row counts by journal section.
    pub async fn counts(&self) -> Result<JournalCounts, JournalError> {
        let (
            commands,
            operations,
            attempts_prepared,
            attempts_dispatched,
            attempts_completed,
            attempts_failed_before_dispatch,
            attempts_failed_known,
            attempts_outcome_unknown,
            attempts_reconciled,
            events_emitted,
            events_acked,
        ): (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
            "SELECT \
             (SELECT COUNT(*) FROM commands), \
             (SELECT COUNT(*) FROM operations), \
             (SELECT COUNT(*) FROM attempts WHERE status = 'prepared'), \
             (SELECT COUNT(*) FROM attempts WHERE status = 'dispatched'), \
             (SELECT COUNT(*) FROM attempts WHERE status = 'completed'), \
             (SELECT COUNT(*) FROM attempts WHERE status = 'failed_before_dispatch'), \
             (SELECT COUNT(*) FROM attempts WHERE status = 'failed_known'), \
             (SELECT COUNT(*) FROM attempts WHERE status = 'outcome_unknown'), \
             (SELECT COUNT(*) FROM attempts WHERE status = 'reconciled'), \
             (SELECT COUNT(*) FROM outgoing_events), \
             (SELECT COUNT(*) FROM outgoing_events WHERE acked_at IS NOT NULL)",
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(JournalCounts {
            commands,
            operations,
            attempts_prepared,
            attempts_dispatched,
            attempts_completed,
            attempts_failed_before_dispatch,
            attempts_failed_known,
            attempts_outcome_unknown,
            attempts_reconciled,
            events_emitted,
            events_acked,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reasonbraid_core::fixture::Fixture;

    /// A fixture directory for one test, on the repository's own volume, created
    /// exclusively and REMOVED when the test passes (`SIGNOFF-REPAIR.11.2.1.3.2.2`).
    ///
    /// ⚠️ The returned guard must be BOUND to a local: as a temporary it would be
    /// dropped at the end of its statement, taking the journal file with it. Every
    /// call site below binds it, and the journal path is `fixture.join("node.db")`.
    fn test_fixture(name: &str) -> Fixture {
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

    /// Seed the full pre-dispatch chain and return the attempt/operation ids.
    async fn seed_attempt(journal: &Journal, tag: &str) -> (String, String) {
        let cmd_id = format!("cmd_{tag}");
        let payload = serde_json::json!({ "operation": "contribute" });
        journal
            .record_command(&command(&cmd_id, "c1", &payload), now())
            .await
            .expect("record command");
        let op = journal
            .ensure_operation(&cmd_id, now())
            .await
            .expect("ensure operation");
        assert!(op.created);
        let attempt_id = format!("patt_{tag}");
        journal
            .prepare_attempt(&attempt_id, &op.operation_id, now())
            .await
            .expect("prepare attempt");
        (attempt_id, op.operation_id)
    }

    #[tokio::test]
    async fn atomic_known_failure_outer_transaction_preserves_later_rollback_and_context() {
        let fixture = test_fixture("terminal-outer-transaction");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let (attempt, operation) = seed_attempt(&journal, "terminal-outer-transaction").await;
        journal
            .record_dispatch(&attempt, Some("original-handle"), now())
            .await
            .unwrap();
        let before = journal.attempt_summary(&attempt).await.unwrap();
        let history = journal.attempt_history(&attempt).await.unwrap();
        let evidence = serde_json::json!({"reason":"definitive failure"});
        let event = ResultEvent {
            event_id: "outer-transaction-event".into(),
            payload: serde_json::json!({"kind":"work_failed","command_id":"cmd_terminal-outer-transaction","attempt_id":attempt,"reason":"definitive failure"}),
        };
        let at =
            UtcTimestamp::from_unix_parts(now().unix_millis().div_euclid(1_000) + 1, 123_456_789)
                .unwrap();
        let mut tx = journal.pool.begin().await.unwrap();
        let state = transition::write(
            &mut tx,
            transition::Change {
                attempt_id: &attempt,
                transition: ProviderAttemptTransition::FailKnown,
                provider_request_id: None,
                evidence: Some(&evidence),
                event: Some((&event, 8)),
                at,
            },
        )
        .await
        .unwrap();
        assert_eq!(state, ProviderAttemptState::FailedKnown);
        let (version, updated_at, transition_at, emitted_at): (i64, String, String, String) =
            sqlx::query_as(
                "SELECT e.channel_version,a.updated_at,t.at,e.emitted_at FROM outgoing_events e \
                 JOIN attempts a USING(operation_id) JOIN attempt_transitions t USING(attempt_id) \
                 WHERE e.event_id=? AND a.attempt_id=? AND t.to_status='failed_known'",
            )
            .bind(&event.event_id)
            .bind(&attempt)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(
            version, 8,
            "the private writer preserves explicit event context"
        );
        let previous_encoding = at.to_rfc3339();
        assert_eq!(updated_at, previous_encoding);
        assert_eq!(transition_at, previous_encoding);
        assert_eq!(emitted_at, previous_encoding);
        // Model a later component write failing after transition/history/event
        // succeeded. Only the outer owner may decide the final commit boundary.
        let error = sqlx::query(
            "INSERT INTO host_budget_closures(scope_id,closed_at) VALUES('missing-scope','unused')",
        )
        .execute(&mut *tx)
        .await
        .unwrap_err();
        assert!(
            error.to_string().contains("FOREIGN KEY constraint failed"),
            "{error}"
        );
        tx.rollback().await.unwrap();
        assert_eq!(journal.attempt_summary(&attempt).await.unwrap(), before);
        assert_eq!(journal.attempt_history(&attempt).await.unwrap(), history);
        assert!(matches!(
            journal.outgoing_event(&event.event_id).await,
            Err(JournalError::NotFound { what: "event", .. })
        ));
        assert!(journal.pending_events().await.unwrap().is_empty());
        journal
            .record_failed_known_with_event(&attempt, Some(&evidence), &event, now())
            .await
            .unwrap();
        let recorded = journal.outgoing_event(&event.event_id).await.unwrap();
        assert_eq!(
            recorded.channel_version,
            Some(crate::channel::CHANNEL_VERSION)
        );
        assert_eq!(recorded.operation_id, operation);
        assert_eq!(
            serde_json::from_str::<Value>(&recorded.payload).unwrap(),
            event.payload
        );
        assert_eq!(
            journal.attempt_summary(&attempt).await.unwrap().status,
            "failed_known"
        );
    }

    #[tokio::test]
    async fn atomic_known_failure_rolls_back_state_and_history_on_event_collision() {
        for unknown in [false, true] {
            let fixture = test_fixture(if unknown {
                "failed-proof-atomic"
            } else {
                "failed-direct-atomic"
            });
            let journal = Journal::open(fixture.join("node.db")).await.unwrap();
            let (attempt, operation) = seed_attempt(&journal, "atomic-known-failure").await;
            journal
                .record_dispatch(&attempt, Some("provider-handle"), now())
                .await
                .unwrap();
            if unknown {
                journal
                    .record_outcome_unknown(&attempt, Some("lost response"), now())
                    .await
                    .unwrap();
            }
            let before: (String, Option<String>, Option<String>) = sqlx::query_as(
                "SELECT status, provider_request_id, evidence FROM attempts WHERE attempt_id = ?",
            )
            .bind(&attempt)
            .fetch_one(&journal.pool)
            .await
            .unwrap();
            let history = journal.attempt_history(&attempt).await.unwrap().len();
            let original = serde_json::json!({"kind":"existing-event"});
            journal
                .record_outgoing_event("evt_collision", &operation, &original, now())
                .await
                .unwrap();
            let failure = serde_json::json!({"reason":"definitive failure"});
            let mut event = ResultEvent {
                event_id: "evt_collision".into(),
                payload: serde_json::json!({"kind":"work_failed", "attempt_id":attempt}),
            };
            assert!(journal
                .record_failed_known_with_event(&attempt, Some(&failure), &event, now())
                .await
                .is_err());
            let unchanged: (String, Option<String>, Option<String>) = sqlx::query_as(
                "SELECT status, provider_request_id, evidence FROM attempts WHERE attempt_id = ?",
            )
            .bind(&attempt)
            .fetch_one(&journal.pool)
            .await
            .unwrap();
            assert_eq!(
                unchanged, before,
                "a receipt collision cannot leave a terminal failure behind"
            );
            assert_eq!(
                journal.attempt_history(&attempt).await.unwrap().len(),
                history
            );
            let pending = journal.pending_events().await.unwrap();
            assert_eq!(pending.len(), 1);
            assert_eq!(
                serde_json::from_str::<Value>(&pending[0].payload).unwrap(),
                original
            );
            event.event_id = "evt_failure".into();
            journal
                .record_failed_known_with_event(&attempt, Some(&failure), &event, now())
                .await
                .unwrap();
            let after = journal.attempt_summary(&attempt).await.unwrap();
            assert_eq!(after.status, "failed_known");
            assert_eq!(
                after.provider_request_id.as_deref(),
                Some("provider-handle")
            );
            let pending = journal.pending_events().await.unwrap();
            let receipt = pending
                .iter()
                .find(|e| e.event_id == event.event_id)
                .unwrap();
            assert_eq!(receipt.operation_id, operation);
            assert_eq!(
                serde_json::from_str::<Value>(&receipt.payload).unwrap(),
                event.payload
            );
            assert_eq!(
                journal.attempt_history(&attempt).await.unwrap().len(),
                history + 1
            );
        }
    }

    /// The durability profile is applied AND recorded: pragmas verify on the live
    /// connection and the meta row carries the profile the read-only CLI reports.
    #[tokio::test]
    async fn open_applies_and_records_the_durability_profile() {
        let fixture = test_fixture("profile");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let health = journal.health().await.unwrap();
        assert_eq!(health.journal_mode, "wal");
        assert_eq!(health.synchronous, "FULL");
        assert_eq!(health.foreign_keys, 1);
        assert_eq!(health.user_version, 20, "migrations set the schema version");
        assert_eq!(health.quick_check, "ok");
        assert!(health.busy_timeout_ms > 0);
    }

    /// A transport redelivery of the same command records exactly one row and reports
    /// `already_known` on the replay.
    #[tokio::test]
    async fn record_command_is_idempotent_by_command_id() {
        let fixture = test_fixture("cmd");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let payload = serde_json::json!({ "operation": "contribute" });
        let cmd = command("cmd_x", "c7", &payload);
        let first_at = UtcTimestamp::from_unix_parts(1_800_000_000, 123_456_789).unwrap();
        let first = journal.record_command(&cmd, first_at).await.unwrap();
        assert!(!first.already_known);
        let replay = journal
            .record_command(&cmd, first_at.checked_add_millis(1_000).unwrap())
            .await
            .unwrap();
        assert!(replay.already_known, "redelivery must be reported as known");
        let counts = journal.counts().await.unwrap();
        assert_eq!(counts.commands, 1, "one command row despite redelivery");
        let (received_at, recorded_at): (String, String) = sqlx::query_as(
            "SELECT c.received_at,r.recorded_at FROM commands c \
             JOIN retry_admission_observations r USING(command_id) \
             WHERE c.command_id=? AND r.observation_key='initial'",
        )
        .bind(cmd.command_id)
        .fetch_one(&journal.pool)
        .await
        .unwrap();
        let previous_encoding = "2027-01-15T08:00:00.123456789+00:00";
        assert_eq!(received_at, previous_encoding);
        assert_eq!(recorded_at, previous_encoding);
    }

    /// A duplicated command never creates a second local operation: the operation is
    /// keyed 1:1 on the command id (KICKOFF WP3 acceptance).
    #[tokio::test]
    async fn ensure_operation_creates_exactly_once() {
        let fixture = test_fixture("op");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let payload = serde_json::json!({ "operation": "contribute" });
        journal
            .record_command(&command("cmd_y", "c9", &payload), now())
            .await
            .unwrap();
        let created_at = UtcTimestamp::from_unix_parts(1_800_000_000, 123_456_789).unwrap();
        let first = journal.ensure_operation("cmd_y", created_at).await.unwrap();
        assert!(first.created);
        let replay = journal
            .ensure_operation("cmd_y", created_at.checked_add_millis(1_000).unwrap())
            .await
            .unwrap();
        assert!(
            !replay.created,
            "duplicate command must not create a second operation"
        );
        assert_eq!(first.operation_id, replay.operation_id);
        assert_eq!(journal.counts().await.unwrap().operations, 1);
        let saved_at: String =
            sqlx::query_scalar("SELECT created_at FROM operations WHERE operation_id=?")
                .bind(&first.operation_id)
                .fetch_one(&journal.pool)
                .await
                .unwrap();
        assert_eq!(saved_at, "2027-01-15T08:00:00.123456789+00:00");

        let missing = journal.ensure_operation("cmd_absent", now()).await;
        assert!(matches!(
            missing,
            Err(JournalError::NotFound {
                what: "command",
                ..
            })
        ));
    }

    /// The happy path writes the before/after boundary ledger, and moves the core
    /// machine forbids are rejected — the journal cannot reach a state the domain
    /// machine does not allow.
    #[tokio::test]
    async fn attempt_lifecycle_writes_the_boundary_ledger() {
        let fixture = test_fixture("lifecycle");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let (attempt_id, _op) = seed_attempt(&journal, "life").await;
        let t0 = now();

        journal
            .record_dispatch(&attempt_id, Some("prv_abc"), t0)
            .await
            .unwrap();
        journal
            .record_completed(&attempt_id, Some(&serde_json::json!({ "ok": true })), t0)
            .await
            .unwrap();

        let history = journal.attempt_history(&attempt_id).await.unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].from_status, "prepared");
        assert_eq!(history[0].to_status, "dispatched");
        assert_eq!(history[1].from_status, "dispatched");
        assert_eq!(history[1].to_status, "completed");
        assert_eq!(history[0].seq + 1, history[1].seq);
        let saved_at = t0.to_rfc3339();
        assert_eq!(history[0].at, saved_at);
        assert_eq!(history[1].at, saved_at);
        assert_eq!(
            journal
                .attempt_summary(&attempt_id)
                .await
                .unwrap()
                .updated_at,
            saved_at
        );

        // A second completion is invalid: the machine rejects, nothing is written.
        let again = journal.record_completed(&attempt_id, None, now()).await;
        assert!(matches!(again, Err(JournalError::InvalidTransition(_))));
        assert_eq!(
            journal.attempt_history(&attempt_id).await.unwrap().len(),
            2,
            "the rejected move wrote nothing"
        );

        // Unknown attempt ids are NotFound, never a silent no-op.
        let missing = journal.record_dispatch("patt_nope", None, now()).await;
        assert!(matches!(
            missing,
            Err(JournalError::NotFound {
                what: "attempt",
                ..
            })
        ));
    }

    /// THE acceptance: a crash after the dispatch boundary record but before a result
    /// is recovered as `outcome_unknown` — never retried silently, never guessed.
    #[tokio::test]
    async fn crash_after_dispatch_before_result_recovers_to_outcome_unknown() {
        let fixture = test_fixture("crash-dispatch");
        let path = fixture.join("node.db");
        let (attempt_id, _op) = {
            let journal = Journal::open(&path).await.unwrap();
            let ids = seed_attempt(&journal, "kpd").await;
            journal
                .record_dispatch(&ids.0, Some("prv_kpd"), now())
                .await
                .unwrap();
            ids
        }; // "crash": the handle is dropped with the dispatch committed, no result.

        let journal = Journal::open(&path).await.unwrap();
        let report = journal.recover(now()).await.unwrap();
        assert!(report.safe_to_redeliver.is_empty());
        assert_eq!(report.now_ambiguous.len(), 1);
        let ambiguous = &report.now_ambiguous[0];
        assert_eq!(ambiguous.attempt_id, attempt_id);
        assert_eq!(ambiguous.status, "outcome_unknown");
        assert_eq!(
            ambiguous.provider_request_id.as_deref(),
            Some("prv_kpd"),
            "the proof handle recorded at the boundary survives the crash"
        );
        let history = journal.attempt_history(&attempt_id).await.unwrap();
        assert_eq!(history.last().unwrap().to_status, "outcome_unknown");

        // Recovery is idempotent: a second run finds nothing left to reclassify.
        let again = journal.recover(now()).await.unwrap();
        assert_eq!(again.now_ambiguous.len(), 1);
        assert_eq!(journal.attempt_history(&attempt_id).await.unwrap().len(), 2);
    }

    /// A crash BEFORE the dispatch boundary is `safe_to_redeliver`: the boundary was
    /// never crossed, so redelivery cannot duplicate a provider effect.
    #[tokio::test]
    async fn crash_before_dispatch_is_safe_to_redeliver() {
        let fixture = test_fixture("crash-prepared");
        let path = fixture.join("node.db");
        let (attempt_id, _op) = {
            let journal = Journal::open(&path).await.unwrap();
            seed_attempt(&journal, "kpp").await
        }; // "crash" right after prepare, before any dispatch.

        let journal = Journal::open(&path).await.unwrap();
        let report = journal.recover(now()).await.unwrap();
        assert!(report.now_ambiguous.is_empty());
        assert_eq!(report.safe_to_redeliver.len(), 1);
        assert_eq!(report.safe_to_redeliver[0].attempt_id, attempt_id);
        assert_eq!(report.safe_to_redeliver[0].status, "prepared");
        // The prepared row is unchanged — classification only.
        let pending = journal.pending_attempts().await.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].status, "prepared");
    }

    /// A crash AFTER a result was recorded leaves the terminal state untouched.
    #[tokio::test]
    async fn crash_after_result_is_untouched_by_recover() {
        let fixture = test_fixture("crash-completed");
        let path = fixture.join("node.db");
        let (attempt_id, _op) = {
            let journal = Journal::open(&path).await.unwrap();
            let ids = seed_attempt(&journal, "kpc").await;
            journal.record_dispatch(&ids.0, None, now()).await.unwrap();
            journal
                .record_completed(&ids.0, Some(&serde_json::json!({ "ok": true })), now())
                .await
                .unwrap();
            ids
        }; // "crash" after the completed record.

        let journal = Journal::open(&path).await.unwrap();
        let report = journal.recover(now()).await.unwrap();
        assert!(report.safe_to_redeliver.is_empty());
        assert!(report.now_ambiguous.is_empty(), "completed is terminal");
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

    /// The acceptance's escape hatch: an ambiguous attempt whose result the adapter
    /// can PROVE lands on the proven terminal state (§11.3 provider lookup). Without
    /// proof, nothing but adjudication can move it.
    #[tokio::test]
    async fn prove_result_lands_ambiguous_on_proven_terminal_states() {
        let fixture = test_fixture("prove");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();

        // Proved success.
        let (a1, _) = seed_attempt(&journal, "prv1").await;
        journal
            .record_dispatch(&a1, Some("prv_1"), now())
            .await
            .unwrap();
        journal
            .record_outcome_unknown(&a1, Some("timeout"), now())
            .await
            .unwrap();
        journal
            .prove_result(
                &a1,
                ProvenStatus::Completed,
                None,
                Some(&serde_json::json!({ "status_lookup": "completed" })),
                now(),
            )
            .await
            .unwrap();
        let history = journal.attempt_history(&a1).await.unwrap();
        assert_eq!(history.last().unwrap().to_status, "completed");

        // Proved failure.
        let (a2, _) = seed_attempt(&journal, "prv2").await;
        journal.record_dispatch(&a2, None, now()).await.unwrap();
        journal
            .record_outcome_unknown(&a2, None, now())
            .await
            .unwrap();
        journal
            .prove_result(
                &a2,
                ProvenStatus::FailedKnown,
                Some("prv_2"),
                Some(&serde_json::json!({ "status_lookup": "failed" })),
                now(),
            )
            .await
            .unwrap();
        let summary = journal.ambiguous_attempts().await.unwrap();
        assert!(
            summary.iter().all(|a| a.attempt_id != a2),
            "a proven attempt is no longer ambiguous"
        );
        let history = journal.attempt_history(&a2).await.unwrap();
        assert_eq!(history.last().unwrap().to_status, "failed_known");

        // Proving on a non-ambiguous attempt is refused by the core machine.
        let (a3, _) = seed_attempt(&journal, "prv3").await;
        let refused = journal
            .prove_result(&a3, ProvenStatus::Completed, None, None, now())
            .await;
        assert!(matches!(refused, Err(JournalError::InvalidTransition(_))));
    }

    /// An authorized adjudication ends ambiguity: `outcome_unknown → reconciled`.
    #[tokio::test]
    async fn reconcile_lands_ambiguous_on_reconciled() {
        let fixture = test_fixture("reconcile");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let (attempt_id, _) = seed_attempt(&journal, "rec").await;
        journal
            .record_dispatch(&attempt_id, None, now())
            .await
            .unwrap();
        journal
            .record_outcome_unknown(&attempt_id, None, now())
            .await
            .unwrap();
        journal.reconcile(&attempt_id, now()).await.unwrap();
        assert!(journal.ambiguous_attempts().await.unwrap().is_empty());
        assert_eq!(
            journal
                .attempt_history(&attempt_id)
                .await
                .unwrap()
                .last()
                .unwrap()
                .to_status,
            "reconciled"
        );
        // Reconciling something that was never ambiguous is refused.
        let (a2, _) = seed_attempt(&journal, "rec2").await;
        let refused = journal.reconcile(&a2, now()).await;
        assert!(matches!(refused, Err(JournalError::InvalidTransition(_))));
    }

    /// Boundary-before-boundary ordering: the dispatch record is durable AND visible
    /// to a second connection before the adapter would be invoked — a crash at the
    /// adapter-call seam cannot lose the boundary fact.
    #[tokio::test]
    async fn boundary_record_is_durable_and_visible_before_the_adapter_runs() {
        let fixture = test_fixture("boundary");
        let path = fixture.join("node.db");
        let journal = Journal::open(&path).await.unwrap();
        let (attempt_id, _op) = seed_attempt(&journal, "bnd").await;

        journal
            .record_dispatch(&attempt_id, Some("prv_bnd"), now())
            .await
            .unwrap();

        // A SEPARATE read-only handle — the equivalent of the operator's CLI running
        // beside the node — already sees the boundary record.
        let reader = Journal::open_readonly(&path).await.unwrap();
        let visible = reader.pending_attempts().await.unwrap();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].attempt_id, attempt_id);
        assert_eq!(visible[0].status, "dispatched");
        assert_eq!(visible[0].provider_request_id.as_deref(), Some("prv_bnd"));
    }

    /// Emitted events deduplicate by event id, and acknowledgement is idempotent —
    /// the ack survives redelivery and the event leaves the pending view exactly once.
    #[tokio::test]
    async fn outgoing_events_and_acknowledgement() {
        let fixture = test_fixture("events");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let (_attempt_id, op) = seed_attempt(&journal, "evt").await;

        let payload = serde_json::json!({ "event_type": "contribution.ready" });
        let emitted_at = UtcTimestamp::from_unix_parts(1_800_000_000, 123_456_789).unwrap();
        let acked_at = emitted_at.checked_add_millis(1_000).unwrap();
        let first = journal
            .record_outgoing_event("evt_1", &op, &payload, emitted_at)
            .await
            .unwrap();
        assert!(!first.already_known);
        let replay = journal
            .record_outgoing_event("evt_1", &op, &payload, acked_at)
            .await
            .unwrap();
        assert!(replay.already_known);

        let pending = journal.pending_events().await.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].event_id, "evt_1");

        assert!(journal
            .acknowledge_event("evt_1", "c42", acked_at)
            .await
            .unwrap());
        assert!(journal.pending_events().await.unwrap().is_empty());
        let counts = journal.counts().await.unwrap();
        assert_eq!(counts.events_emitted, 1);
        assert_eq!(counts.events_acked, 1);
        // Redelivered ack: idempotent, not an error.
        assert!(!journal
            .acknowledge_event("evt_1", "c43", acked_at.checked_add_millis(1_000).unwrap(),)
            .await
            .unwrap());
        let (emission, acknowledgement, cursor): (String, String, String) = sqlx::query_as(
            "SELECT emitted_at,acked_at,ack_cursor FROM outgoing_events WHERE event_id='evt_1'",
        )
        .fetch_one(&journal.pool)
        .await
        .unwrap();
        assert_eq!(emission, "2027-01-15T08:00:00.123456789+00:00");
        assert_eq!(acknowledgement, "2027-01-15T08:00:01.123456789+00:00");
        assert_eq!(cursor, "c42");
        // Acking an unknown event is NotFound.
        let missing = journal.acknowledge_event("evt_nope", "c42", now()).await;
        assert!(matches!(
            missing,
            Err(JournalError::NotFound { what: "event", .. })
        ));
    }

    /// Deterministic post-dispatch failures are recorded as proven states, never
    /// laundered into ambiguity: `failed_known` from a definitive runtime failure,
    /// `failed_before_dispatch` when the boundary was never crossed.
    #[tokio::test]
    async fn deterministic_failures_are_proven_not_ambiguous() {
        let fixture = test_fixture("failures");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();

        let (a1, _) = seed_attempt(&journal, "fbd").await;
        journal
            .record_failed_before_dispatch(&a1, Some("adapter spawn refused"), now())
            .await
            .unwrap();
        let summary = journal.pending_attempts().await.unwrap();
        assert!(
            summary.iter().all(|a| a.attempt_id != a1),
            "failed_before_dispatch is terminal, not pending"
        );

        let (a2, _) = seed_attempt(&journal, "fk").await;
        journal.record_dispatch(&a2, None, now()).await.unwrap();
        journal
            .record_failed_known(&a2, Some(&serde_json::json!({ "http_status": 429 })), now())
            .await
            .unwrap();
        assert_eq!(
            journal
                .attempt_history(&a2)
                .await
                .unwrap()
                .last()
                .unwrap()
                .to_status,
            "failed_known"
        );
    }

    /// Garbage files and missing files fail cleanly: the journal refuses to open what
    /// is not a journal, and the read-only handle refuses a file with no meta.
    #[tokio::test]
    async fn garbage_and_missing_files_fail_cleanly() {
        let fixture = test_fixture("garbage");
        let dir = fixture.path();

        let garbage = dir.join("garbage.db");
        std::fs::write(&garbage, b"this is not a sqlite database").unwrap();
        let err = Journal::open(&garbage).await.unwrap_err();
        assert!(err.to_string().contains("not a database"), "got: {err}");

        let missing = dir.join("absent.db");
        let err = Journal::open_readonly(&missing).await.unwrap_err();
        assert!(matches!(err, JournalError::Sql(_)), "got: {err}");

        // A real journal (with meta) opens read-only fine.
        let journal = Journal::open(dir.join("real.db")).await.unwrap();
        let reader = Journal::open_readonly(journal.path()).await.unwrap();
        assert_eq!(reader.health().await.unwrap().synchronous, "FULL");
    }

    /// The node's acknowledgement cursor: 0 on a fresh journal, a round trip once set,
    /// and an overwrite stays idempotent (the handshake reports the LATEST value).
    #[tokio::test]
    async fn acknowledgement_cursor_round_trips() {
        let fixture = test_fixture("cursor");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        assert_eq!(journal.last_acked_cursor().await.unwrap(), 0);
        journal.set_last_acked_cursor(7).await.unwrap();
        assert_eq!(journal.last_acked_cursor().await.unwrap(), 7);
        journal.set_last_acked_cursor(9).await.unwrap();
        assert_eq!(journal.last_acked_cursor().await.unwrap(), 9);
    }

    /// Pending operations are exactly those without a terminal attempt — the "pending
    /// local operation IDs" the reconnect handshake reports.
    #[tokio::test]
    async fn pending_operations_are_those_without_a_terminal_attempt() {
        let fixture = test_fixture("pending-ops");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        // op1: no attempt at all → pending.
        let (_attempt_id, op1) = {
            let (attempt_id, op) = seed_attempt(&journal, "p1").await;
            // leave it prepared (non-terminal)
            (attempt_id, op)
        };
        // op2: attempt completed → NOT pending.
        let (_a2, _op2) = {
            let (attempt_id, op) = seed_attempt(&journal, "p2").await;
            journal
                .record_dispatch(&attempt_id, None, now())
                .await
                .unwrap();
            journal
                .record_completed(&attempt_id, None, now())
                .await
                .unwrap();
            (attempt_id, op)
        };
        // op3: ambiguous → still pending (no terminal state).
        let (_a3, _op3) = {
            let (attempt_id, op) = seed_attempt(&journal, "p3").await;
            journal
                .record_dispatch(&attempt_id, None, now())
                .await
                .unwrap();
            journal
                .record_outcome_unknown(&attempt_id, None, now())
                .await
                .unwrap();
            (attempt_id, op)
        };

        let pending = journal.pending_operations().await.unwrap();
        assert_eq!(pending.len(), 2, "got {pending:?}");
        assert!(pending.contains(&op1));
        let ids = journal.operation_ids().await.unwrap();
        assert_eq!(ids.len(), 3);
    }

    /// The `known_events` handshake path: a pending event whose acknowledgement was
    /// lost is marked acknowledged ONLY when both ids match — never an overwrite.
    #[tokio::test]
    async fn known_event_acknowledgement_matches_both_ids() {
        let fixture = test_fixture("known-event");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let (_attempt_id, op) = seed_attempt(&journal, "ke").await;
        let payload = json_for_test();
        journal
            .record_outgoing_event("evt_ke", &op, &payload, now())
            .await
            .unwrap();

        // A known event with a WRONG event id is a no-op (never overwrites).
        let wrong = journal
            .acknowledge_known_event(&op, "evt_other", 5, now())
            .await
            .unwrap();
        assert!(!wrong);
        assert_eq!(journal.pending_events().await.unwrap().len(), 1);

        // The matching pair marks it acknowledged with the cursor.
        let ok = journal
            .acknowledge_known_event(&op, "evt_ke", 5, now())
            .await
            .unwrap();
        assert!(ok);
        assert!(journal.pending_events().await.unwrap().is_empty());

        // Re-applying is a no-op, not an error.
        let again = journal
            .acknowledge_known_event(&op, "evt_ke", 5, now())
            .await
            .unwrap();
        assert!(!again);
    }

    /// Pending events carry their bodies, so the reconnect path can re-emit them with
    /// their original ids and payloads.
    #[tokio::test]
    async fn pending_events_carry_their_payloads() {
        let fixture = test_fixture("event-payload");
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let (_attempt_id, op) = seed_attempt(&journal, "ep").await;
        let payload = json_for_test();
        journal
            .record_outgoing_event("evt_ep", &op, &payload, now())
            .await
            .unwrap();
        let pending = journal.pending_events().await.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].event_id, "evt_ep");
        let back: Value = serde_json::from_str(&pending[0].payload).unwrap();
        assert_eq!(back, payload);
    }

    fn json_for_test() -> Value {
        serde_json::json!({ "event_type": "contribution.ready", "note": "re-emit me" })
    }
}
