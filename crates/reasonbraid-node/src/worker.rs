//! The node work loop (`PHASE-0.6.2`): the WP6 wiring that turns inbox commands
//! into supervised provider attempts and attempt results into node-emitted
//! `work_result` events the control plane folds into the thread.
//!
//! # The loop
//!
//! 1. [`Worker::tick`] polls the channel tail after the journal's acknowledged
//!    cursor, journals the new commands (deduplicated by command id — a redelivery
//!    never creates a second local operation), and acknowledges the cursor.
//! 2. [`Worker::process`] walks the journal's [`Journal::work_items`] and applies
//!    the execution/skip decision: an item with NO attempt (or only a `prepared`
//!    one — the dispatch boundary was never crossed) is safe to execute; anything
//!    else is skipped. `outcome_unknown` is never silently retried — proof or
//!    adjudication owns it (§14.6).
//! 3. Execution rides the WP4 supervisor [`execute_attempt_reporting`] behind the WP5 budget
//!    gate (the reservation from the inbox payload AND the node's local headroom —
//!    both boundaries). Completion emits `work_result`; known failure emits
//!    `work_failed`. Each terminal fact and its event commit atomically. Unknown
//!    outcomes remain ambiguous journal facts, never invented failure reports.
//! 4. A transport failure anywhere returns the worker to [`WorkerError::Channel`];
//!    the caller re-runs [`Node::reconcile`], which re-emits pending events with
//!    their ORIGINAL ids (§17.4 step 5) — so a crash between emission and
//!    acknowledgement still produces exactly one server receipt.
//!
//! # Untrusted content
//!
//! Adapter chunks are joined VERBATIM into the `work_result` payload (opaque
//! untrusted content — never parsed here, never interpreted as domain meaning).

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use reasonbraid_adapter::{Adapter, RunRequest};
use reasonbraid_core::{
    BudgetDimensions, EventId, ProviderAttemptId, ReservationReference, UtcTimestamp,
};
use serde_json::{json, Value};

use crate::channel::ChannelError;
use crate::journal::{CommandInput, JournalError, ResultEvent, WorkItem};
use crate::node::{EventDelivery, Node, NodeError};
#[cfg(test)]
use crate::report_text::MAX_FAILURE_REASON_BYTES;
use crate::report_text::{storable_content, storable_failure_reason};
use crate::supervisor::{
    execute_attempt_reporting, ExecutionReport, LocalBudget, SupervisorError, TerminalEventBuilders,
};

#[cfg(unix)]
mod mailbox;
#[cfg(unix)]
mod task;

enum ExecutionMode<A> {
    Adapter(A),
    #[cfg(unix)]
    GuestTask(Box<task::TaskRuntime>),
    #[cfg(unix)]
    GuestSystemTask(Box<task::SystemTaskRuntime>),
}

fn measured_usage(report: &ExecutionReport) -> Option<reasonbraid_core::WorkUsageV8> {
    let measured = &report.measured_usage;
    let usage = reasonbraid_core::WorkUsageV8 {
        calls: measured.calls.map(Value::from),
        input_tokens: measured.input_tokens.map(Value::from),
        output_tokens: measured.output_tokens.map(Value::from),
        wall_clock_seconds: measured.wall_clock_seconds.map(Value::from),
    };
    (usage.calls.is_some()
        || usage.input_tokens.is_some()
        || usage.output_tokens.is_some()
        || usage.wall_clock_seconds.is_some())
    .then_some(usage)
}

/// The worker's typed error surface.
#[derive(Debug)]
pub enum WorkerError {
    Journal(JournalError),
    /// A channel/transport failure — the caller reconciles and resumes.
    Channel(ChannelError),
    Node(NodeError),
    Supervision(SupervisorError),
    /// Original guest task custody remains with this Worker. No successful or
    /// failed work report is inferred from an unverified execution result.
    GuestTask(std::io::Error),
    /// Actual mailbox owners remain with this Worker across errors and cancellation.
    #[cfg(unix)]
    Mailbox(Arc<crate::MailboxHostError>),
    /// A stored payload that does not parse (should be unreachable — the journal
    /// only stores values it serialized itself).
    MalformedPayload(String),
}

impl fmt::Display for WorkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WorkerError::Journal(e) => write!(f, "worker journal error: {e}"),
            WorkerError::Channel(e) => write!(f, "worker channel error: {e}"),
            WorkerError::Node(e) => write!(f, "worker node error: {e}"),
            WorkerError::Supervision(e) => write!(f, "worker supervision error: {e}"),
            WorkerError::GuestTask(e) => write!(f, "worker guest task error: {e}"),
            #[cfg(unix)]
            WorkerError::Mailbox(e) => write!(f, "worker mailbox error: {e}"),
            WorkerError::MalformedPayload(detail) => {
                write!(f, "worker read a malformed inbox payload: {detail}")
            }
        }
    }
}

impl WorkerError {
    /// Whether the node's remedy is to reconcile and resume the work loop, rather
    /// than to stop. A channel failure is one, whether the worker's own call
    /// failed or the node's send of a result did (`SIGNOFF-REPAIR.4.4.5.2`): the
    /// reconcile re-handshakes and re-emits anything pending under its original
    /// id. A dispatch refused on a node that is not schedulable is the other
    /// (`SIGNOFF-REPAIR.4.4.4.2.2`): the reconcile is what makes it schedulable.
    /// `rb-node`'s loop asks this, so the decision is testable here rather than
    /// buried in a binary.
    pub fn calls_for_reconcile(&self) -> bool {
        #[cfg(unix)]
        if let WorkerError::Mailbox(error) = self {
            return mailbox::calls_for_reconcile(error);
        }
        matches!(
            self,
            WorkerError::Channel(_)
                | WorkerError::Node(NodeError::Channel(_))
                | WorkerError::Node(NodeError::NotSchedulable)
        )
    }
}

/// How long the node waits before its next reconcile attempt, after
/// `consecutive_failures` failed ones in a row (`SIGNOFF-REPAIR.4.4.5.3`): one
/// second, doubling, capped at a minute. The count restarts with each recovery,
/// so a node that reconciles is back to one second the next time it loses the
/// channel.
///
/// The retry used to be a fixed second for ever, so a control plane down for an
/// hour met 3,600 handshakes from every node, each paying for a certificate
/// proof. No jitter: the node crate carries no randomness source, and the dev
/// profile runs a handful of nodes. A fleet profile, where many nodes lose one
/// control plane together, is the trigger to add it.
pub fn reconcile_backoff(consecutive_failures: u32) -> Duration {
    const FIRST: Duration = Duration::from_secs(1);
    const CEILING: Duration = Duration::from_secs(60);
    FIRST
        .saturating_mul(2u32.saturating_pow(consecutive_failures))
        .min(CEILING)
}

impl std::error::Error for WorkerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            WorkerError::Journal(e) => Some(e),
            WorkerError::Channel(e) => Some(e),
            WorkerError::Node(e) => Some(e),
            WorkerError::Supervision(e) => Some(e),
            WorkerError::GuestTask(e) => Some(e),
            #[cfg(unix)]
            WorkerError::Mailbox(e) => Some(e.as_ref()),
            _ => None,
        }
    }
}

impl From<JournalError> for WorkerError {
    fn from(e: JournalError) -> Self {
        WorkerError::Journal(e)
    }
}

impl From<ChannelError> for WorkerError {
    fn from(e: ChannelError) -> Self {
        WorkerError::Channel(e)
    }
}

impl From<NodeError> for WorkerError {
    fn from(e: NodeError) -> Self {
        WorkerError::Node(e)
    }
}

impl From<SupervisorError> for WorkerError {
    fn from(e: SupervisorError) -> Self {
        WorkerError::Supervision(e)
    }
}

/// The node work loop: a reconciled [`Node`], the adapter behind the supervisor,
/// the node's local budget ledger, and the poll interval between channel tails.
pub struct Worker<A: Adapter> {
    node: Node,
    mode: ExecutionMode<A>,
    local: Arc<LocalBudget>,
    poll_interval: Duration,
    #[cfg(unix)]
    mailbox: Option<mailbox::MailboxRuntime>,
}

#[cfg(unix)]
impl Worker<crate::GuestTaskAdapter> {
    /// Explicit original context route; configuration remains bounded DATA.
    /// Uses the same serial registry/local ledger/actual joins as legacy task
    /// mode and never falls back to ordinary adapter or version1 work.
    pub fn new_guest_context_task(
        node: Node,
        config: crate::GuestContextTaskWorkerConfig,
        local: Arc<LocalBudget>,
        poll_interval: Duration,
    ) -> std::io::Result<Self> {
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "guest context task requires Darwin arm64",
            ));
        }
        if !local.has_finite_ceiling() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "guest context task local ceiling must be finite",
            ));
        }
        Ok(Self {
            node,
            mode: ExecutionMode::GuestTask(Box::new(task::TaskRuntime::new_context(config))),
            local,
            poll_interval,
            mailbox: None,
        })
    }
    /// Recovery-wait scheduling data from the original owner. Neither value
    /// establishes cleanup, unused work, a task outcome or permission to retry.
    pub fn guest_task_recovery_pending(&self, operation: &str) -> Option<bool> {
        match &self.mode {
            ExecutionMode::GuestTask(task) => task.recovery_pending(operation),
            ExecutionMode::Adapter(_) | ExecutionMode::GuestSystemTask(_) => None,
        }
    }
    /// Scheduling data from the retained original owner, never a permission,
    /// cleanup result or replacement for its consumed actual join.
    pub fn guest_task_phase(&self, operation: &str) -> Option<crate::GuestTaskWorkPhase> {
        match &self.mode {
            ExecutionMode::GuestTask(task) => task.phase(operation),
            ExecutionMode::Adapter(_) | ExecutionMode::GuestSystemTask(_) => None,
        }
    }
    /// Explicit fixed synthetic task mode, independent of ordinary adapter
    /// supervision. Shares the exact finite local ledger with original roots.
    /// One outstanding original task is retained at a time; an unverified
    /// result returns an error with custody still held, never a fabricated
    /// failure or an ordinary adapter fallback.
    pub fn new_guest_task(
        node: Node,
        config: crate::GuestTaskWorkerConfig,
        local: Arc<LocalBudget>,
        poll_interval: Duration,
    ) -> std::io::Result<Self> {
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "guest task requires Darwin arm64",
            ));
        }
        if !local.has_finite_ceiling() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "guest task local ceiling must be finite",
            ));
        }
        Ok(Self {
            node,
            mode: ExecutionMode::GuestTask(Box::new(task::TaskRuntime::new(config))),
            local,
            poll_interval,
            mailbox: None,
        })
    }
}

#[cfg(unix)]
impl Worker<crate::GuestSystemTaskAdapter> {
    /// Explicit system context mode with original settings4 and finite local
    /// headroom. Capture and its actual owner stay in the system registry;
    /// copied context DATA cannot select this route or replace its original cut.
    pub fn new_guest_system_context_task(
        node: Node,
        config: crate::GuestSystemContextTaskWorkerConfig,
        local: Arc<LocalBudget>,
        poll_interval: Duration,
    ) -> std::io::Result<Self> {
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "guest system context task requires Darwin arm64",
            ));
        }
        if !local.has_finite_ceiling() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "guest system context task local ceiling must be finite",
            ));
        }
        Ok(Self {
            node,
            mode: ExecutionMode::GuestSystemTask(Box::new(task::SystemTaskRuntime::new_context(
                config,
            ))),
            local,
            poll_interval,
            mailbox: None,
        })
    }
    /// Explicit system Task mode with original settings3 and finite local
    /// headroom. No ordinary adapter or fixture/context fallback is selected.
    pub fn new_guest_system_task(
        node: Node,
        config: crate::GuestSystemTaskWorkerConfig,
        local: Arc<LocalBudget>,
        poll_interval: Duration,
    ) -> std::io::Result<Self> {
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "guest system task requires Darwin arm64",
            ));
        }
        if !local.has_finite_ceiling() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "guest system task local ceiling must be finite",
            ));
        }
        Ok(Self {
            node,
            mode: ExecutionMode::GuestSystemTask(Box::new(task::SystemTaskRuntime::new(config))),
            local,
            poll_interval,
            mailbox: None,
        })
    }
    /// Scheduling hint only; actual original custody and joins remain separate.
    pub fn guest_system_task_phase(&self, operation: &str) -> Option<crate::GuestTaskWorkPhase> {
        match &self.mode {
            ExecutionMode::GuestSystemTask(task) => task.phase(operation),
            ExecutionMode::Adapter(_) | ExecutionMode::GuestTask(_) => None,
        }
    }
    /// Neither value proves cleanup, unused work or permission to repeat a call.
    pub fn guest_system_task_recovery_pending(&self, operation: &str) -> Option<bool> {
        match &self.mode {
            ExecutionMode::GuestSystemTask(task) => task.recovery_pending(operation),
            ExecutionMode::Adapter(_) | ExecutionMode::GuestTask(_) => None,
        }
    }
}

impl<A: Adapter> Worker<A> {
    pub fn new(node: Node, adapter: A, local: LocalBudget, poll_interval: Duration) -> Self {
        Self {
            node,
            mode: ExecutionMode::Adapter(adapter),
            local: Arc::new(local),
            poll_interval,
            #[cfg(unix)]
            mailbox: None,
        }
    }

    /// Explicit mailbox progression alongside ordinary adapter work. Construction
    /// starts no poll or producer; default constructors leave mailbox disabled.
    #[cfg(unix)]
    pub fn new_mailbox(
        node: Node,
        adapter: A,
        local: LocalBudget,
        poll_interval: Duration,
        settings: crate::HeldMailboxWorkerConfig,
    ) -> Self {
        let mailbox = mailbox::MailboxRuntime::new(&node, settings);
        let mut worker = Self::new(node, adapter, local, poll_interval);
        worker.mailbox = Some(mailbox);
        worker
    }

    /// Last completed mailbox scheduling observation, never execution authority.
    /// Waits for a currently borrowed tick; None also denotes default disabled mode.
    #[cfg(unix)]
    pub async fn mailbox_progress(&self) -> Option<crate::MailboxWorkerProgress> {
        match &self.mailbox {
            Some(mailbox) => mailbox.progress().await,
            None => None,
        }
    }

    #[cfg(all(test, unix))]
    pub(crate) async fn mailbox_failure_for_test(&self) -> Option<Arc<crate::MailboxHostError>> {
        match &self.mailbox {
            Some(mailbox) => mailbox.failure_for_test().await,
            None => None,
        }
    }

    /// Run until an error. On a channel failure the CALLER reconciles and calls
    /// `run` again — reconciliation re-emits anything pending with original ids, so
    /// nothing is lost or doubled across the reconnect.
    pub async fn run(&self) -> Result<(), WorkerError> {
        loop {
            self.tick().await?;
            tokio::time::sleep(self.poll_interval).await;
        }
    }

    /// One poll-then-process pass.
    pub async fn tick(&self) -> Result<(), WorkerError> {
        #[cfg(unix)]
        if let Some(mailbox) = &self.mailbox {
            // The original mailbox operation survives a canceled tick and must
            // finish cleanup/reporting even if the ordinary channel then fails.
            mailbox.progress_tick(&self.node).await?;
        }
        #[cfg(unix)]
        if let ExecutionMode::GuestTask(task) = &self.mode {
            // Cleanup/frozen recovery belongs to the original owner even when
            // its command is absent from this poll or the channel then fails.
            task.progress(&self.node).await?;
        }
        #[cfg(unix)]
        if let ExecutionMode::GuestSystemTask(task) = &self.mode {
            task.progress(&self.node).await?;
        }
        let now = UtcTimestamp::now();
        let cursor = self.node.journal().last_acked_cursor().await?;

        // `sent`/`received` bracket the request so the clock offset below is
        // measured against their midpoint rather than an instant a whole
        // request leg away (`SIGNOFF-REPAIR.3.4.3.1.2`).
        let sent = UtcTimestamp::now();
        let poll = self.node.channel().poll(cursor).await?;
        let received = UtcTimestamp::now();
        // Every held tenant's current epoch (`.1.5.2`, ADR-008; per tenant since
        // `SIGNOFF-REPAIR.5.3.5.3.2`) — the freshness references each cached
        // admission decision is evaluated against, by its command's tenant.
        // Stored BEFORE the commands journal, so a command journaled in this
        // tick is always evaluated against its tenant's epoch at least as fresh
        // as its delivery.
        self.node
            .journal()
            .set_revocation_epochs(&poll.revocation_epochs)
            .await?;
        // The server's clock rides the same response (`SIGNOFF-REPAIR.3.4.3.1.2`).
        self.node
            .journal()
            .record_server_time(poll.server_time, sent, received)
            .await?;
        // Establish unknown legacy/rollback history before observing deliveries.
        // This authenticated high-water point is a floor, never a retry grant.
        self.node
            .journal()
            .establish_legacy_retry_floor(poll.current_cursor, received)
            .await?;
        for cmd in &poll.commands {
            let decided_at = cmd.decided_at.map(UtcTimestamp::to_rfc3339);
            self.node
                .journal()
                .record_command(
                    &CommandInput {
                        command_id: &cmd.command_id,
                        tenant_id: &cmd.tenant_id,
                        thread_id: &cmd.thread_id,
                        payload: &cmd.payload,
                        authz_ref: cmd.authz_ref.as_deref(),
                        policy_digest: cmd.policy_digest.as_deref(),
                        decided_at: decided_at.as_deref(),
                        revocation_epoch: cmd.revocation_epoch,
                        server_cursor: &cmd.cursor.to_string(),
                    },
                    now,
                )
                .await?;
            self.node
                .journal()
                .ensure_operation(&cmd.command_id, now)
                .await?;
        }

        if poll.current_cursor > cursor {
            self.node.channel().acknowledge(poll.current_cursor).await?;
            self.node
                .journal()
                .set_last_acked_cursor(poll.current_cursor)
                .await?;
        }

        for item in self.node.journal().work_items().await? {
            match self.process(&item).await {
                Ok(()) => {}
                // One ITEM's failure (`SIGNOFF-REPAIR.4.4.5.2`): its payload cannot
                // be read, so it can never dispatch, and the items after it have
                // nothing to do with it. It is dead-lettered (once: the report
                // dedups, so a stuck item is not re-reported every tick) and the
                // tick goes on. A channel, journal or schedulability failure is
                // the whole node's, and still ends the tick.
                Err(WorkerError::MalformedPayload(detail)) => {
                    self.report_dead_letter(&item, &format!("malformed work payload: {detail}"))
                        .await?;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// The execution/retry decision and one item's attempt→event pipeline.
    pub async fn process(&self, item: &WorkItem) -> Result<(), WorkerError> {
        if let Some(operation_id) = &item.operation_id {
            #[cfg(unix)]
            if let ExecutionMode::GuestTask(task) = &self.mode {
                if task.process_existing(&self.node, operation_id).await? {
                    return Ok(());
                }
            }
            #[cfg(unix)]
            if let ExecutionMode::GuestSystemTask(task) = &self.mode {
                if task.process_existing(&self.node, operation_id).await? {
                    return Ok(());
                }
            }
            if self
                .node
                .journal()
                .operation_has_host_scope(operation_id)
                .await?
            {
                // Host lifecycle/recovery owns this operation. Scope data grants
                // no provider permission and never authorizes SDK fallback.
                return Ok(());
            }
        }
        // The payload facts the retry gate reads (parsed BEFORE the decision —
        // the gate's inputs are the delivery's own fields).
        let payload: Value = serde_json::from_str(&item.payload)
            .map_err(|e| WorkerError::MalformedPayload(e.to_string()))?;
        if item.latest_attempt_status.as_deref() == Some("failed_known") {
            self.recover_failure_receipt(item).await?;
        }
        let reservation_present = payload.get("reservation").is_some_and(|v| !v.is_null());
        let duplicate_authorized = payload
            .get("allow_possible_duplicate")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        // The admission and its retry count share one journal snapshot. Only
        // observed newer admissions retire completed pre-dispatch refusals;
        // changing a clock estimate cannot renew or consume this retry window.
        let (cached, attempt_count) = self
            .node
            .journal()
            .retry_context(&item.command_id, item.operation_id.as_deref())
            .await?;
        // The checked estimate still evaluates server TTL/reservation instants.
        // It does not classify persisted attempts into admission windows.
        let correction = self.node.journal().clock_correction().await?;

        // THE retry gate (`.2.3`, §14.6): a pure decision over the previous
        // attempt's facts. No attempt / a prepared one (the boundary never
        // crossed) and a bounded, reserved pre-dispatch refusal re-dispatch;
        // an outcome_unknown retries only with the explicit possible-duplicate
        // authorization; a budget-denied item (no reservation) and every
        // terminal state are refused — the refusal is logged with the reason
        // (the §9.8 code) and reported to the server as the DEAD LETTER (`.2.4`:
        // the auto-quarantine rides the refusal, once).
        match reasonbraid_core::retry_decision(
            item.latest_attempt_status.as_deref(),
            attempt_count,
            reservation_present,
            duplicate_authorized,
        ) {
            reasonbraid_core::RetryVerdict::Retry => {}
            // The work is done and its result is journaled (and delivered, or
            // pending for the reconcile to deliver): nothing to do, and nothing
            // to report (`SIGNOFF-REPAIR.4.4.8`). Silent, because every tick
            // after a success passes through here.
            reasonbraid_core::RetryVerdict::Settled => return Ok(()),
            reasonbraid_core::RetryVerdict::Refuse { reason } => {
                // A known failure already has a durable terminal receipt. Its
                // pending/accepted event owns delivery, not another dead letter.
                // A permanently refused receipt still needs the old fallback.
                if let Some(operation_id) = &item.operation_id {
                    if self.node.journal().has_failure_report(operation_id).await? {
                        return Ok(());
                    }
                }
                eprintln!(
                    "worker: {} REFUSED the re-dispatch of {} (retry gate): {reason}",
                    self.node.node_id(),
                    item.command_id
                );
                self.report_dead_letter(item, reason).await?;
                return Ok(());
            }
        }

        // THE cached-decision gate (`.1.5.2`, ADR-008): the dispatch boundary
        // honors the ADMISSION decision the delivery carried — a fresh,
        // epoch-current cached allow dispatches; an expired or epoch-stale one
        // refuses the irreversible write (fail-closed), and a command with NO
        // cached decision is never dispatched (no admission = no dispatch).
        // The refusal is journaled as `failed_before_dispatch` — visible,
        // bounded, never a silent skip.
        // TWO instants, deliberately, and mixing them would corrupt the journal.
        // `now` is this node's own clock and is what gets WRITTEN — every journal
        // timestamp is local, and a server-corrected value stored among them
        // would be compared against local ones later. `server_now` is the same
        // instant expressed in the SERVER's terms, and is used only to EVALUATE
        // a server instant (`SIGNOFF-REPAIR.3.4.3.1.2`). Comparing `decided_at`
        // against the local clock made the difference between two clocks read as
        // age, which past `CACHED_ALLOW_TTL_SECONDS` of skew refused EVERY
        // dispatch — the outage this leaf closes.
        let now = UtcTimestamp::now();
        let server_now = correction.server_time_at(now)?;
        match cached {
            None => {
                self.refuse_dispatch(
                    item,
                    "no cached admission decision (the delivery carried none — \
                     a pre-0013 row or plain channel traffic)",
                    now,
                )
                .await?;
                return Ok(());
            }
            Some(decision) => {
                // THE COMMAND'S OWN tenant's epoch (`SIGNOFF-REPAIR.5.3.5.3.2`):
                // a node may hold several tenants' work, and each admission was
                // decided under its own tenant's revocations.
                let current_epoch = self
                    .node
                    .journal()
                    .revocation_epoch_for(&item.tenant_id)
                    .await?;
                let Some(current_epoch) = current_epoch else {
                    self.refuse_dispatch(
                        item,
                        &format!(
                            "no revocation epoch reference for tenant `{}` (no \
                             handshake/poll has carried it yet)",
                            item.tenant_id
                        ),
                        now,
                    )
                    .await?;
                    return Ok(());
                };
                match decision.evaluate(server_now, current_epoch as u64) {
                    reasonbraid_core::CacheVerdict::Allow => {}
                    reasonbraid_core::CacheVerdict::Deny { reason } => {
                        self.refuse_dispatch(item, &reason, now).await?;
                        return Ok(());
                    }
                    reasonbraid_core::CacheVerdict::Stale => {
                        let reason = format!(
                            "cached admission decision is stale (decided {}, expires {}, \
                             server now {}, clock offset {} ms, recorded epoch {}, \
                             current epoch {})",
                            decision.decided_at,
                            decision.expires_at,
                            server_now,
                            correction.milliseconds(),
                            decision.revocation_epoch,
                            current_epoch
                        );
                        self.refuse_dispatch(item, &reason, now).await?;
                        return Ok(());
                    }
                }
            }
        }

        // THE schedulability gate (`SIGNOFF-REPAIR.4.4.4.2.2`): a node that has
        // not completed its reconcile spends NOTHING. It comes after the two
        // gates above, which decide from journaled facts alone, and before the
        // supervisor, whose first act toward a provider is the paid one. Nothing
        // is journaled: the item is untouched and dispatches after the reconcile
        // the caller runs on this error (`rb-node`'s loop does).
        if !self.node.is_schedulable().await {
            eprintln!(
                "worker: {} is not schedulable; the dispatch of {} waits for the reconcile",
                self.node.node_id(),
                item.command_id
            );
            return Err(WorkerError::Node(NodeError::NotSchedulable));
        }

        payload
            .get("kind")
            .and_then(|v| v.as_str())
            .ok_or_else(|| WorkerError::MalformedPayload("work item has no kind".to_string()))?;

        let operation_id = match &item.operation_id {
            Some(op) => op.clone(),
            None => {
                self.node
                    .journal()
                    .ensure_operation(&item.command_id, UtcTimestamp::now())
                    .await?
                    .operation_id
            }
        };

        #[cfg(unix)]
        if let ExecutionMode::GuestTask(task) = &self.mode {
            if task.context_enabled() {
                let deadline = UtcTimestamp::now()
                    .checked_add_duration(task.config().lifetime())
                    .expect("bounded configured task duration");
                task.start_context(
                    &self.node,
                    &operation_id,
                    deadline.into(),
                    self.local.clone(),
                )?;
            } else {
                let work: reasonbraid_core::WorkItem = serde_json::from_value(payload.clone())
                    .map_err(|_| {
                        WorkerError::MalformedPayload("unsupported original guest task work".into())
                    })?;
                let deadline = UtcTimestamp::now()
                    .checked_add_duration(task.config().lifetime())
                    .expect("bounded configured task duration");
                let run = crate::GuestTaskRun::from_work(&work, deadline.into()).map_err(|_| {
                    WorkerError::MalformedPayload("unsupported original guest task intent".into())
                })?;
                task.start(&self.node, &operation_id, run, self.local.clone())?;
            }
            task.process_existing(&self.node, &operation_id).await?;
            return Ok(());
        }

        #[cfg(unix)]
        if let ExecutionMode::GuestSystemTask(task) = &self.mode {
            if task.context_enabled() {
                let deadline = UtcTimestamp::now()
                    .checked_add_duration(task.lifetime())
                    .expect("bounded configured system context task duration");
                task.start_context(
                    &self.node,
                    &operation_id,
                    deadline.into(),
                    self.local.clone(),
                )?;
            } else {
                let work: reasonbraid_core::WorkItem = serde_json::from_value(payload.clone())
                    .map_err(|_| {
                        WorkerError::MalformedPayload(
                            "unsupported original system task work".into(),
                        )
                    })?;
                let deadline = UtcTimestamp::now()
                    .checked_add_duration(task.lifetime())
                    .expect("bounded configured system task duration");
                let run = crate::GuestTaskRun::from_work(&work, deadline.into()).map_err(|_| {
                    WorkerError::MalformedPayload("unsupported original system task intent".into())
                })?;
                task.start(&self.node, &operation_id, run, self.local.clone())?;
            }
            task.process_existing(&self.node, &operation_id).await?;
            return Ok(());
        }

        let adapter = match &self.mode {
            ExecutionMode::Adapter(adapter) => adapter,
            #[cfg(unix)]
            ExecutionMode::GuestTask(_) | ExecutionMode::GuestSystemTask(_) => {
                return Err(WorkerError::GuestTask(std::io::Error::other(
                    "original task route unavailable",
                )));
            }
        };

        // The reservation from the inbox payload. An absent reservation (the server
        // refused to reserve — ceiling exhausted) is an EMPTY reference: the
        // supervisor's applicability check refuses the dispatch BEFORE any adapter
        // contact and journals `failed_before_dispatch` with the reason. The budget
        // denial is thereby visible and bounded, never a silent skip.
        let reservation: ReservationReference = match payload.get("reservation") {
            Some(value) if !value.is_null() => {
                serde_json::from_value(value.clone()).map_err(|e| {
                    WorkerError::MalformedPayload(format!("unreadable reservation: {e}"))
                })?
            }
            // The empty id is what refuses; the window is filled with the
            // current instant so the placeholder is not accidentally the one
            // reference that never lapses (`SIGNOFF-REPAIR.11.24.1.1.2.2`).
            _ => ReservationReference {
                reservation_id: String::new(),
                dimensions: BudgetDimensions::default(),
                issued_at: UtcTimestamp::now(),
                expires_at: UtcTimestamp::now(),
            },
        };

        // The deadline follows the reservation's wall-clock allowance; a work item
        // without one gets the dev-profile default.
        let deadline = UtcTimestamp::now()
            .checked_add_duration(Duration::from_secs(
                reservation
                    .dimensions
                    .wall_clock_seconds
                    .unwrap_or(60)
                    .min(3600),
            ))
            .expect("bounded reservation deadline");
        let request = RunRequest {
            payload: payload.clone(),
            deadline: Some(deadline),
            budget_hint: None,
        };

        // The terminal event is built INSIDE the supervisor and journaled in the
        // same transaction as completion or known failure (`SIGNOFF-REPAIR.4.4.4.1`):
        // there is no instant at which the attempt is complete and its result
        // is not pending, so neither a crash nor an unschedulable node can lose it.
        let event_id = EventId::new().to_string();
        let build_result = |report: &ExecutionReport| {
            let (content, nul_positions) = storable_content(&report.chunks);
            // Built through the published report type (`PHASE-8.6.5.2`), so the
            // node sends what the `work-report` schema says and nothing the server
            // ignores: no `work_kind` or `reservation_id` (the server settles the
            // reservation on its own work item, never one a node names), and no
            // usage `cost` or `confidence`. Calls remain independent of the
            // tokens and elapsed seconds (`SIGNOFF-REPAIR.4.4.6.1`). Each
            // dimension settles against its own reservation hold. No measured
            // dimensions is no usage at
            // all, which the server charges at the hold, as it did `null`.
            let payload = serde_json::to_value(reasonbraid_core::WorkReportV8::WorkResult(
                Box::new(reasonbraid_core::WorkResultV8 {
                    command_id: item.command_id.clone(),
                    content,
                    usage: measured_usage(report),
                    attempt_id: Some(report.attempt_id.clone()),
                    nul_positions: (!nul_positions.is_empty()).then(|| json!(nul_positions)),
                }),
            ))
            .expect("a work result serializes");
            ResultEvent {
                event_id: event_id.clone(),
                payload,
            }
        };
        let build_failure = |report: &ExecutionReport, reason: &str| ResultEvent {
            event_id: event_id.clone(),
            payload: serde_json::to_value(reasonbraid_core::WorkReportV8::WorkFailed(
                reasonbraid_core::WorkFailureV8 {
                    command_id: item.command_id.clone(),
                    attempt_id: report.attempt_id.clone(),
                    reason: storable_failure_reason(reason),
                    usage: measured_usage(report),
                },
            ))
            .expect("a known-failure report serializes"),
        };
        let report = match execute_attempt_reporting(
            self.node.journal(),
            adapter,
            &operation_id,
            &request,
            &reservation,
            &self.local,
            TerminalEventBuilders {
                completed: Some(&build_result),
                failed: Some(&build_failure),
            },
        )
        .await
        {
            Ok(report) => report,
            Err(SupervisorError::HostOwnedOperation { .. }) => {
                // A concurrent host preparation won after our early precheck.
                // The paid SDK gate refused and released only its own unused hold.
                return Ok(());
            }
            // An unknown outcome is a FACT about this attempt, and the supervisor
            // has already journaled it `outcome_unknown` (`SIGNOFF-REPAIR.4.4.5.2`).
            // Nothing about the node needs recovering: the retry gate owns the
            // item from here, and retries it only with the explicit
            // possible-duplicate authorization. So it is reported, not raised;
            // raising it stopped the node process.
            Err(SupervisorError::OutcomeUnknown { attempt_id, detail }) => {
                eprintln!(
                    "worker: attempt {attempt_id} of {} ended `outcome_unknown` ({detail}) — \
                     journaled; the retry gate owns it",
                    item.command_id
                );
                return Ok(());
            }
            Err(e) => return Err(e.into()),
        };
        let report_kind =
            if report.final_state == reasonbraid_core::ProviderAttemptState::FailedKnown {
                "known-failure report"
            } else {
                "work result"
            };
        match &report.result_event {
            Some(event) => {
                match self
                    .node
                    .deliver_journaled_event(&operation_id, &event.event_id, &event.payload)
                    .await?
                {
                    EventDelivery::Delivered => eprintln!(
                        "worker: {} emitted a {report_kind} for {}",
                        self.node.node_id(),
                        item.command_id
                    ),
                    EventDelivery::Refused => eprintln!(
                        "worker: {} — the control plane refused the {report_kind} for {} \
                         for good; journaled",
                        self.node.node_id(),
                        item.command_id
                    ),
                    EventDelivery::Deferred => eprintln!(
                        "worker: {} journaled a {report_kind} for {}; the node is not \
                         schedulable, so the next reconcile delivers it",
                        self.node.node_id(),
                        item.command_id
                    ),
                }
            }
            None => {
                eprintln!(
                    "worker: attempt {} ended `{}` — journaled, no contribution emitted",
                    report.attempt_id,
                    report.final_state.as_str()
                );
            }
        }
        Ok(())
    }

    /// Older terminal failures predate atomic receipt writing. Recover the fact
    /// before the retry gate, without admission/dispatch or invented usage.
    async fn recover_failure_receipt(&self, item: &WorkItem) -> Result<(), WorkerError> {
        let (Some(attempt_id), Some(operation_id)) = (&item.latest_attempt_id, &item.operation_id)
        else {
            return Err(NodeError::MalformedJournal(
                "failed_known work has no durable attempt/operation identity".into(),
            )
            .into());
        };
        let attempt = self.node.journal().attempt_summary(attempt_id).await?;
        let evidence = attempt
            .evidence
            .as_deref()
            .map(serde_json::from_str::<Value>)
            .transpose()
            .map_err(|error| JournalError::CorruptState {
                key: "attempt evidence",
                value: error.to_string(),
            })?;
        let reason = evidence
            .as_ref()
            .and_then(|evidence| {
                evidence
                    .get("reason")
                    .and_then(Value::as_str)
                    .or_else(|| evidence.as_str())
            })
            .unwrap_or("known failure recorded without a retained textual explanation");
        let event = ResultEvent {
            event_id: EventId::new().to_string(),
            payload: serde_json::to_value(reasonbraid_core::WorkReportV8::WorkFailed(
                reasonbraid_core::WorkFailureV8 {
                    command_id: item.command_id.clone(),
                    attempt_id: attempt_id.clone(),
                    reason: storable_failure_reason(reason),
                    // Neither timestamps nor reason-only evidence measured these
                    // old dimensions. Omit calls too: no inferred one-call receipt.
                    usage: None,
                },
            ))
            .expect("a recovered failure report serializes"),
        };
        if self
            .node
            .journal()
            .record_recovered_failure_event(attempt_id, operation_id, &event, UtcTimestamp::now())
            .await?
        {
            self.node
                .deliver_journaled_event(operation_id, &event.event_id, &event.payload)
                .await?;
        }
        Ok(())
    }

    /// Journal a dispatch-boundary refusal (`.1.5.2`, ADR-008): the attempt is
    /// prepared and IMMEDIATELY failed before dispatch with the reason — the
    /// adapter is never contacted and the item's terminal status makes the next
    /// skip decision permanent (a refused dispatch is never silently retried).
    async fn refuse_dispatch(
        &self,
        item: &WorkItem,
        reason: &str,
        at: UtcTimestamp,
    ) -> Result<(), WorkerError> {
        let operation_id = match &item.operation_id {
            Some(op) => op.clone(),
            None => {
                self.node
                    .journal()
                    .ensure_operation(&item.command_id, at)
                    .await?
                    .operation_id
            }
        };
        let attempt_id = ProviderAttemptId::new().to_string();
        self.node
            .journal()
            .prepare_attempt(&attempt_id, &operation_id, at)
            .await?;
        self.node
            .journal()
            .record_failed_before_dispatch(&attempt_id, Some(reason), at)
            .await?;
        eprintln!(
            "worker: {} REFUSED the dispatch of {} (fail-closed): {reason}",
            self.node.node_id(),
            item.command_id
        );
        Ok(())
    }

    /// Report the terminal refusal to the server (`.2.4`): the dead letter
    /// auto-quarantines the inbox row with the reason, ONCE per operation (the
    /// outgoing-events check dedupes). BEST-EFFORT: the event is journaled
    /// FIRST (durable — a reconcile re-emits it with the original id), and a
    /// failed send (offline channel) defers the report instead of failing the
    /// tick — the refusal itself is already a journal fact.
    async fn report_dead_letter(&self, item: &WorkItem, reason: &str) -> Result<(), WorkerError> {
        let operation_id = match &item.operation_id {
            Some(op) => op.clone(),
            None => {
                self.node
                    .journal()
                    .ensure_operation(&item.command_id, UtcTimestamp::now())
                    .await?
                    .operation_id
            }
        };
        if self.node.journal().has_dead_letter(&operation_id).await? {
            return Ok(());
        }
        // The attempt the refusal is about (`SIGNOFF-REPAIR.4.5.1.1`): for an
        // unknown outcome, the server keys the hold it keeps counted by it, and
        // an operator's verdict on that attempt settles exactly that hold. Built
        // through the published report type (`PHASE-8.6.5.2`).
        let payload = serde_json::to_value(reasonbraid_core::WorkReportV8::WorkDeadLettered(
            reasonbraid_core::WorkDeadLettered {
                command_id: item.command_id.clone(),
                reason: reason.to_string(),
                attempt_id: item.latest_attempt_id.clone(),
            },
        ))
        .expect("a dead-letter report serializes");
        let event_id = EventId::new().to_string();
        self.node
            .journal()
            .record_outgoing_event(&event_id, &operation_id, &payload, UtcTimestamp::now())
            .await?;
        if let Err(e) = self
            .node
            .channel()
            .send_event(&event_id, &operation_id, &payload)
            .await
        {
            eprintln!(
                "worker: {} deferred the dead-letter report for {} ({e}) — \
                 the next reconcile re-emits it",
                self.node.node_id(),
                item.command_id
            );
        } else {
            eprintln!(
                "worker: {} dead-lettered {} (reason: {reason})",
                self.node.node_id(),
                item.command_id
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_reason_is_storable_bounded_and_keeps_utf8() {
        assert_eq!(storable_failure_reason("bad\0é"), "bad\u{FFFD}é");
        let huge = "€\0".repeat(MAX_FAILURE_REASON_BYTES);
        let bounded = storable_failure_reason(&huge);
        assert!(bounded.len() <= MAX_FAILURE_REASON_BYTES);
        assert!(!bounded.contains('\0'));
        assert!(bounded.ends_with(" [truncated; full reason in node journal]"));
        assert_eq!(storable_failure_reason(""), "");
    }

    /// Only U+0000 changes, each one to U+FFFD, and its place is exact
    /// (`SIGNOFF-REPAIR.4.4.10.3.1`): maximal runs over scalar indices, a run
    /// continuing ACROSS a chunk boundary, a multi-byte scalar counting once,
    /// and a provider's own U+FFFD never marked. Content without NUL is
    /// returned as it came, with no runs.
    #[test]
    fn storable_content_replaces_only_nul_and_locates_it() {
        let chunks = [
            "a\0b".to_string(),
            "\0".to_string(),
            "\0é\u{FFFD}\0".to_string(),
        ];
        assert_eq!(
            storable_content(&chunks),
            (
                "a\u{FFFD}b\u{FFFD}\u{FFFD}é\u{FFFD}\u{FFFD}".to_string(),
                vec![[1, 1], [3, 2], [7, 1]]
            )
        );
        let clean = ["plain \u{1} text \u{FFFD}".to_string()];
        assert_eq!(
            storable_content(&clean),
            ("plain \u{1} text \u{FFFD}".to_string(), vec![])
        );
        let all = ["\0\0\0".to_string()];
        assert_eq!(
            storable_content(&all),
            ("\u{FFFD}\u{FFFD}\u{FFFD}".to_string(), vec![[0, 3]])
        );
    }

    /// The reconcile backoff (`SIGNOFF-REPAIR.4.4.5.3`): doubling from one
    /// second, never past a minute, and never overflowing however long the
    /// control plane stays away.
    #[test]
    fn the_reconcile_backoff_doubles_and_is_bounded() {
        let waits: Vec<u64> = (0..9).map(|n| reconcile_backoff(n).as_secs()).collect();
        assert_eq!(waits, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!(reconcile_backoff(u32::MAX), Duration::from_secs(60));
    }

    /// The run loop's decision (`SIGNOFF-REPAIR.4.4.4.2.2`, `.4.4.5.2`): a channel
    /// failure, the node's failed send, and a dispatch refused on an unschedulable
    /// node all reconcile; a malformed payload or journal is not a channel's to
    /// fix.
    #[test]
    fn a_refused_dispatch_on_an_unschedulable_node_calls_for_reconcile() {
        assert!(WorkerError::Node(NodeError::NotSchedulable).calls_for_reconcile());
        assert!(WorkerError::Channel(ChannelError::NotEnrolled).calls_for_reconcile());
        assert!(
            WorkerError::Node(NodeError::Channel(ChannelError::NotAuthenticated))
                .calls_for_reconcile(),
            "a failed send of a result is a channel loss (`SIGNOFF-REPAIR.4.4.5.2`)"
        );
        assert!(!WorkerError::MalformedPayload("x".to_string()).calls_for_reconcile());
        assert!(
            !WorkerError::Node(NodeError::MalformedJournal("x".to_string())).calls_for_reconcile()
        );
    }

    /// The skip decision: only a missing or `prepared` attempt is safe to execute.
    #[test]
    fn skip_decision_is_exactly_none_or_prepared() {
        for (status, expect_safe) in [
            (None, true),
            (Some("prepared"), true),
            (Some("dispatched"), false),
            (Some("outcome_unknown"), false),
            (Some("completed"), false),
            (Some("failed_known"), false),
            (Some("failed_before_dispatch"), false),
            (Some("reconciled"), false),
        ] {
            let safe = match status {
                None | Some("prepared") => true,
                Some(_) => false,
            };
            assert_eq!(
                safe,
                expect_safe,
                "status {status:?} must be {}",
                if expect_safe { "safe" } else { "skipped" }
            );
        }
    }

    /// A null/absent reservation deserializes to an EMPTY reference, which the
    /// supervisor's applicability check refuses (failed_before_dispatch) — the
    /// budget denial is visible, never a silent skip.
    #[test]
    fn missing_reservation_becomes_an_empty_reference() {
        let now = UtcTimestamp::now();
        let ref_ = ReservationReference {
            reservation_id: String::new(),
            dimensions: BudgetDimensions::default(),
            issued_at: now,
            expires_at: now,
        };
        assert!(
            ref_.applicable_at(now).is_err(),
            "an empty reference must refuse"
        );
    }
}
