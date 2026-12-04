//! The node lifecycle facade (`PHASE-0.3.2`): journal + outbound channel + the
//! reconciliation gate.
//!
//! A [`Node`] is NOT schedulable until reconciliation completes (`KICKOFF.md` WP3,
//! `ROADMAP.md` §17.4 step 7). `reconcile` walks the reconnect protocol end to end:
//!
//! 1. classify crashed attempts (`dispatched → outcome_unknown`) in the journal;
//! 2. report the node's durable resume facts — last acknowledged cursor, pending local
//!    operation ids, ambiguous attempts;
//! 3. journal the replayed commands (deduplicated by command id — a redelivered
//!    command never creates a second local operation);
//! 4. apply the server's reconciliation directives (adjudicated → `reconciled`;
//!    `needs_adjudication` → the attempt stays visibly `outcome_unknown`);
//! 5. re-emit pending events with their ORIGINAL ids (§17.4 step 5), and mark events
//!    the server reports holding as acknowledged;
//! 6. acknowledge the cursor server-side and record it locally;
//! 7. only then become `Schedulable`.
//!
//! Any failure along the way leaves the node NOT schedulable (Offline): the next
//! `reconcile` retries the whole protocol, which is idempotent by construction.

pub(crate) use mailbox::NeverStartedMailboxOriginal;
pub(crate) use mailbox::{
    CompletedMailboxControllerRetirement, JoinedMailboxCompletion, NeverStartedMailboxHost,
};
#[cfg(unix)]
pub use mailbox::{
    MailboxCycleBuildError, MailboxCycleController, MailboxCyclePhase, MailboxHostCallController,
    MailboxHostCycleController, MailboxHostCyclePhase, MailboxHostNextController,
    MailboxHostNextKind, MailboxHostNextStep, MailboxHostReportController,
    MailboxHostStartupController, MailboxPollController, MailboxPollProgress, ReadyMailboxHostCall,
    StartedMailboxHost,
};
#[cfg(unix)]
pub use mailbox::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
pub use mailbox::{MailboxHostCallSourcePhase, PreparedMailboxHostCallSource};
#[cfg(unix)]
pub use mailbox::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
#[cfg(unix)]
pub use mailbox::{MailboxHostOperatorSourcesPhase, PreparedMailboxHostOperatorSources};
#[cfg(unix)]
pub use mailbox::{MailboxWorkerController, MailboxWorkerProgress};
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use reasonbraid_core::UtcTimestamp;
use serde_json::Value;
use tokio::sync::RwLock;

use crate::channel::{
    AmbiguousAttempt, ChannelError, Directive, EventReceipt, HandshakeRequest, NodeChannel,
    CHANNEL_VERSION,
};
use crate::journal::{CommandInput, EventSummary, Journal, JournalError, ProvenStatus};

/// Where the node stands with respect to the control plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeState {
    /// No usable connection (fresh node, failed reconcile, or the channel died).
    Offline,
    /// Connected and reconciling: the handshake is in flight or not fully applied.
    Reconciling,
    /// Reconciliation completed: the node may process and emit new work.
    Schedulable,
}

/// A typed node error.
#[derive(Debug)]
pub enum NodeError {
    Journal(JournalError),
    Channel(ChannelError),
    /// An immutable mailbox report could not be reconciled. Its original
    /// intent remains in the separate outbox; no new work is admitted.
    MailboxReports(Box<MailboxReportDeliveryError>),
    /// The journal holds a malformed stored payload (should be unreachable — the
    /// journal only stores values it serialized itself).
    MalformedJournal(String),
    /// An operation that requires a schedulable node was attempted earlier.
    NotSchedulable,
    /// Original delivery context is absent. No version or accounting meaning
    /// can be invented; retain the emission for compatible-writer reconciliation.
    UnversionedEvent {
        event_id: String,
    },
}

impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NodeError::Journal(e) => write!(f, "node journal error: {e}"),
            NodeError::Channel(e) => write!(f, "node channel error: {e}"),
            NodeError::MailboxReports(e) => write!(f, "mailbox outbox reconciliation failed: {e}"),
            NodeError::MalformedJournal(detail) => {
                write!(f, "node journal holds a malformed payload: {detail}")
            }
            NodeError::NotSchedulable => {
                write!(f, "the node is not schedulable yet — reconcile first")
            }
            NodeError::UnversionedEvent { event_id } => write!(
                f, "event `{event_id}` has no saved channel version; retain it and reconcile with its original supported writer before upgrading"
            ),
        }
    }
}

impl std::error::Error for NodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            NodeError::Journal(e) => Some(e),
            NodeError::Channel(e) => Some(e),
            NodeError::MailboxReports(e) => Some(&**e),
            _ => None,
        }
    }
}

impl From<JournalError> for NodeError {
    fn from(e: JournalError) -> Self {
        NodeError::Journal(e)
    }
}

impl From<ChannelError> for NodeError {
    fn from(e: ChannelError) -> Self {
        NodeError::Channel(e)
    }
}

impl From<MailboxReportDeliveryError> for NodeError {
    fn from(error: MailboxReportDeliveryError) -> Self {
        Self::MailboxReports(Box::new(error))
    }
}

mod host_admission;
mod mailbox;
pub use host_admission::{
    ActiveGuestContextTask, ActiveGuestTask, ActiveHostTurn, DispatchedHostCall, FinishingHostTurn,
    GuestContextTaskAttachError, GuestContextTaskAttachment, GuestFixtureAttachError,
    GuestFixtureAttachment, GuestFixturePhase, GuestTaskAttachment, GuestTaskContextError,
    GuestTaskContextPrepareError, GuestTaskPhase, GuestTaskPrepareError, HostCallDispatchError,
    HostTurnFinishError, HostTurnResolutionError, HostTurnStartError, HostTurnUncertaintyError,
    PendingHostCall, PreparedGuestContextTask, PreparedGuestTask, PreparedHostTurn,
    UncertainHostTurn,
};
#[cfg(unix)]
pub use host_admission::{
    GuestCallNoticeKind, GuestCallOffer, GuestControlCreateError, GuestControlReady,
    GuestExecutionObservation, GuestProducerInput, GuestProducerInputError,
    GuestProducerReserveError, GuestSerialEvent, GuestSerialSourceError, GuestSerialSourceParts,
    GuestSerialSourcePhase, GuestSerialSourceRun, GuestSourceCall, GuestSourceCallCustody,
    GuestSourceCallPhase, GuestSourceLaunchError, GuestSystemCallOffer, GuestSystemProducerInput,
    GuestSystemProducerInputError, GuestSystemProducerReserveError, GuestSystemSerialEvent,
    GuestSystemSerialSourceError, GuestSystemSerialSourceParts, GuestSystemSerialSourcePhase,
    GuestSystemSerialSourceRun, GuestSystemSourceCall, GuestSystemSourceCallCustody,
    GuestSystemSourceCallPhase, GuestSystemSourceCompletion, GuestSystemSourceProcessError,
    GuestSystemSourceReady, GuestSystemSourceWorker, GuestTaskControlCreateError, GuestTurnControl,
    GuestTurnUncertainty, GuestWorkerPrepareError, GuestWorkerSources, HostGuestCallPolicy,
    HostGuestConfig, HostGuestPreparationConfig, HostGuestProcessError, HostGuestSystemCallPolicy,
    HostGuestWorker, PreparedGuestSourceFixture, PreparedGuestSystemSource, PreparedHostGuest,
    StoppedGuestSystemSource, StoppedHostGuest,
};
pub use mailbox::{
    ClosedMailboxOriginal, MailboxBeforeDispatchReason, MailboxClaimError, MailboxClaimProgress,
    MailboxCloseError, MailboxDeliveryError, MailboxDeliveryProgress, MailboxHostAttachError,
    MailboxHostAttachment, MailboxHostCallLocalIntent, MailboxHostCallPhase, MailboxHostError,
    MailboxHostLocalIntent, MailboxHostLocalPhase, MailboxHostStartupCleanupPhase,
    MailboxHostStartupPhase, MailboxInspectionError, MailboxLiveStage, MailboxOriginalHistory,
    MailboxOriginalObservation, MailboxPreparationError, MailboxRetainError, MailboxRetainRefusal,
    MailboxStartupCallData, MailboxStartupReadyData, PendingMailboxHostCall,
    PreparedMailboxHostStartup, PreparedMailboxOriginal, PreparedSystemMailboxHostStartup,
    RetainedMailboxOriginal,
};
#[cfg(unix)]
pub use mailbox::{
    MailboxHostChannelPhase, MailboxHostEnvironmentPhase, MailboxHostSourcesPhase,
    PreparedMailboxHostChannel, PreparedMailboxHostEnvironment, PreparedMailboxHostSources,
};
#[cfg(unix)]
pub use mailbox::{
    MailboxHostChildPhase, MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase,
    MailboxHostLaunchPhase, MailboxHostReadyPhase, PreparedMailboxHostChild,
    PreparedMailboxHostClock, PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput,
    PreparedMailboxHostLaunch, PreparedMailboxHostReady,
};
pub use mailbox::{
    MailboxReportDeliveryError, MailboxReportDeliveryPage, MailboxReportDeliveryProgress,
};

/// What became of a journaled event handed to [`Node::deliver_journaled_event`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventDelivery {
    /// Sent and acknowledged.
    Delivered,
    /// Not sent: the node is not schedulable. The event is pending in the journal
    /// and the next reconcile re-emits it with its original id.
    Deferred,
    /// Refused for good by the control plane (`SIGNOFF-REPAIR.4.4.10.2`): journaled
    /// with the refusal, and never offered again.
    Refused,
}

/// A ReasonBraid node: the journal owns its durable local facts, the channel owns its
/// outbound connection, and the state machine owns when it may do work.
#[derive(Clone)]
pub struct Node {
    node_id: String,
    journal: Journal,
    channel: NodeChannel,
    state: Arc<RwLock<NodeState>>,
    reconciliation: Arc<tokio::sync::Mutex<()>>,
    mailbox: Arc<mailbox::Runtime>,
}

impl Node {
    /// Open (or create) the journal at `journal_path` and build the outbound channel
    /// toward `base_url`, proving the node's identity with its workload certificate
    /// (the `.1.2.1` enrollment leaf or a `.1.2.2` rotation). The node starts
    /// `Offline`; call [`Node::reconcile`].
    pub async fn open(
        journal_path: impl AsRef<Path>,
        base_url: impl Into<String>,
        node_id: String,
        cert_der: Vec<u8>,
        key: rcgen::KeyPair,
    ) -> Result<Self, NodeError> {
        // `SIGNOFF-REPAIR.4.2.9`: a rotation must survive a restart. The
        // channel rotates on its own when the leaf nears expiry, and until this
        // sink existed the fresh identity lived only in memory — so a restart
        // loaded the superseded certificate, and a node that stayed down past
        // that certificate's expiry could not rotate its way out (rotation
        // requires a usable certificate) and needed re-enrolling by an operator.
        //
        // The files are the ones `rb-node` already loads at start: `cert.der`
        // and `key.der` beside the journal (ADR-007, §13 — node-local state on
        // the journal's own volume).
        let identity_path = journal_path.as_ref().to_path_buf();
        let channel = NodeChannel::new(base_url, node_id.clone(), cert_der, key)
            .persisting_identity_with(Arc::new(move |cert: &[u8], key: &rcgen::KeyPair| {
                // A failure here is reported and NOT fatal: the node is already
                // holding a working identity, and refusing to continue would
                // turn a degraded-durability condition into an outage. Restart
                // recovers a valid pending publication or refuses; an error
                // before intent can leave the previous identity. Do not claim
                // that every failed persistence stored the new identity.
                if let Err(e) = crate::identity::persist_workload_identity(
                    &identity_path,
                    cert,
                    &key.serialize_der(),
                ) {
                    eprintln!("node: could not persist the rotated identity: {e}");
                }
            }));
        Ok(Self {
            node_id: node_id.clone(),
            journal: Journal::open(journal_path).await?,
            channel,
            state: Arc::new(RwLock::new(NodeState::Offline)),
            reconciliation: Arc::new(tokio::sync::Mutex::new(())),
            mailbox: Arc::new(mailbox::Runtime::default()),
        })
    }

    pub fn node_id(&self) -> &str {
        &self.node_id
    }

    /// The node's journal (the durable local facts; also the operator's inspection target).
    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    /// The node's outbound channel (the worker polls the delivery tail with it).
    pub fn channel(&self) -> &NodeChannel {
        &self.channel
    }

    /// The current lifecycle state.
    pub async fn state(&self) -> NodeState {
        *self.state.read().await
    }

    pub async fn is_schedulable(&self) -> bool {
        self.state().await == NodeState::Schedulable
    }

    /// Run the reconnect protocol end to end; on success the node is [`NodeState::Schedulable`].
    /// On ANY failure the node returns to [`NodeState::Offline`] (nothing half-applied is
    /// claimed as schedulable); the protocol is idempotent, so retrying is always safe.
    pub async fn reconcile(&self) -> Result<(), NodeError> {
        let _reconciliation = self.reconciliation.lock().await;
        if let Err(e) = self.reconcile_inner().await {
            *self.state.write().await = NodeState::Offline;
            return Err(e);
        }
        *self.state.write().await = NodeState::Schedulable;
        Ok(())
    }

    async fn reconcile_inner(&self) -> Result<(), NodeError> {
        *self.state.write().await = NodeState::Reconciling;
        let now = UtcTimestamp::now();

        // 1. Classify crashed attempts BEFORE reporting (dispatched → outcome_unknown).
        self.journal.recover(now.into()).await?;

        // 2. The node's authoritative resume facts (§17.4 step 2).
        let last_acked_cursor = self.journal.last_acked_cursor().await?;
        let pending_operations = self.journal.pending_operations().await?;
        let ambiguous_attempts = self
            .journal
            .ambiguous_attempts()
            .await?
            .into_iter()
            .map(|a| AmbiguousAttempt {
                attempt_id: a.attempt_id,
                operation_id: a.operation_id,
            })
            .collect();

        // 3. The handshake exchange. The certificate + proof are the CHANNEL.s
        //    job (it owns the workload identity): it fills both from the
        //    installed leaf, so the proof always covers what is sent.
        // `sent`/`received` bracket the exchange so the clock offset at 3.6 is
        // measured against their midpoint (`SIGNOFF-REPAIR.3.4.3.1.2`).
        let sent = UtcTimestamp::now();
        let response = self
            .channel
            .handshake(&HandshakeRequest {
                channel_version: CHANNEL_VERSION,
                node_id: self.node_id.clone(),
                last_acked_cursor,
                pending_operations,
                ambiguous_attempts,
                cert_der: String::new(),
                proof_signature: String::new(),
                // Like the two above: the channel fills it, because it owns the
                // workload identity and the proof it signs (`SIGNOFF-REPAIR.4.2.2`).
                nonce: String::new(),
                extensions: None,
            })
            .await?;
        let received = UtcTimestamp::now();

        // 3.5 Every held tenant's current revocation epoch (`.1.5.2`, ADR-008;
        //     per tenant since `SIGNOFF-REPAIR.5.3.5.3.2`) — stored before the
        //     replay journals, so every command journaled here is evaluated
        //     against its tenant's epoch at least as fresh as its delivery.
        self.journal
            .set_revocation_epochs(&response.revocation_epochs)
            .await?;
        // 3.6 The server's clock (`SIGNOFF-REPAIR.3.4.3.1.2`), measured against
        //     the instant this response was taken in. Stored beside the epoch so
        //     the dispatch gate can evaluate `decided_at` in the server's terms
        //     rather than treating the difference between two clocks as age.
        self.journal
            .record_server_time(response.server_time, sent, received)
            .await?;
        // 3.7 The prompt half of a recruitment advertisement
        //     (`SIGNOFF-REPAIR.5.3.5.1.1`): the server counted the open offers
        //     awaiting this node's role. It is a notification, not work — the
        //     offers are read as the role (`GET /v1/calls/offered`), and what a
        //     node does with them beyond saying so is the adapter's or the
        //     operator's, not this loop's.
        if response.offers_pending > 0 {
            eprintln!(
                "node: {} open recruitment offer(s) await this node's role — GET /v1/calls/offered lists them",
                response.offers_pending
            );
        }

        // Bootstrap legacy/rollback retry attribution before replay journaling.
        // A later new admission must cross this authenticated high-water floor.
        self.journal
            .establish_legacy_retry_floor(response.current_cursor, received.into())
            .await?;

        // 4. Journal the replay, deduplicated by command id (a duplicated command never
        //    creates a second local operation). The admission decision metadata rides
        //    the row (`.1.5.2`): the cached decision the dispatch boundary evaluates.
        let mut max_cursor = last_acked_cursor;
        for cmd in &response.replay {
            let decided_at = cmd.decided_at.map(UtcTimestamp::to_rfc3339);
            self.journal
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
                    now.into(),
                )
                .await?;
            self.journal
                .ensure_operation(&cmd.command_id, now.into())
                .await?;
            max_cursor = max_cursor.max(cmd.cursor);
        }

        // 5. Apply the server's reconciliation directives.
        for directive in &response.directives {
            match directive {
                // The verdict lands AS ITSELF, with the server's evidence attached
                // (`SIGNOFF-REPAIR.4.4.1`). Every adjudication used to become
                // `reconciled` whatever the server said, so an operator's
                // `failed_known` or `completed` was flattened and its evidence lost.
                Directive::Adjudicated {
                    attempt_id,
                    terminal,
                    evidence,
                } => {
                    let evidence = serde_json::json!({ "adjudication": evidence });
                    match terminal.as_str() {
                        "reconciled" => {
                            self.journal
                                .reconcile_with_evidence(attempt_id, Some(&evidence), now.into())
                                .await?;
                        }
                        "completed" => {
                            self.journal
                                .prove_result(
                                    attempt_id,
                                    ProvenStatus::Completed,
                                    None,
                                    Some(&evidence),
                                    now.into(),
                                )
                                .await?;
                        }
                        "failed_known" => {
                            self.journal
                                .prove_result(
                                    attempt_id,
                                    ProvenStatus::FailedKnown,
                                    None,
                                    Some(&evidence),
                                    now.into(),
                                )
                                .await?;
                        }
                        // A verdict this node does not know must not close an
                        // ambiguity: the attempt stays `outcome_unknown`, visibly.
                        other => {
                            eprintln!(
                                "node: {} ignored an adjudication of {attempt_id} with an unknown \
                                 terminal `{other}` — the attempt stays outcome_unknown",
                                self.node_id
                            );
                        }
                    }
                }
                Directive::NeedsAdjudication { .. } => {
                    // The attempt stays `outcome_unknown` — bounded and visible, never
                    // silently retried.
                }
            }
        }

        // 6. Re-emit pending events with their ORIGINAL ids (§17.4 step 5) — except the
        //    ones the server reports holding (its `known_events`, built from the pending
        //    operation ids this handshake exchanged): those are provably delivered, so
        //    they are marked acknowledged locally instead of being re-sent. A transport
        //    failure aborts the whole reconcile: the events stay pending and the next
        //    reconcile re-sends them.
        let known: std::collections::HashSet<(String, String)> = response
            .known_events
            .iter()
            .map(|k| (k.operation_id.clone(), k.event_id.clone()))
            .collect();
        for event in self.journal.pending_events().await? {
            if known.contains(&(event.operation_id.clone(), event.event_id.clone())) {
                self.journal
                    .acknowledge_known_event(&event.operation_id, &event.event_id, max_cursor, now)
                    .await?;
                continue;
            }
            let payload: Value = serde_json::from_str(&event.payload)
                .map_err(|e| NodeError::MalformedJournal(e.to_string()))?;
            self.deliver_at(&event.operation_id, &event.event_id, &payload, max_cursor)
                .await?;
        }

        // 7. Acknowledge the cursor server-side and record it locally.
        self.channel.acknowledge(max_cursor).await?;
        self.journal.set_last_acked_cursor(max_cursor).await?;

        // 8. Reconcile fixed mailbox reports before admitting any new work.
        // The private delivery phase requires this actual Reconciling state;
        // it never temporarily marks the Node schedulable to send history.
        self.reconcile_mailbox_reports().await?;

        Ok(())
    }

    /// Emit one event for an operation — schedulable nodes only. Journal FIRST
    /// (§17.4 persist-before-boundary), then send, then mark acknowledged with the
    /// current cursor. On transport failure the event stays pending in the journal
    /// (same id, same payload) and is re-emitted by the next `reconcile`.
    pub async fn emit_event(
        &self,
        operation_id: &str,
        event_id: &str,
        payload: &Value,
    ) -> Result<(), NodeError> {
        if !self.is_schedulable().await {
            return Err(NodeError::NotSchedulable);
        }
        self.journal
            .record_outgoing_event(event_id, operation_id, payload, UtcTimestamp::now())
            .await?;
        let cursor = self.journal.last_acked_cursor().await?;
        self.deliver_at(operation_id, event_id, payload, cursor)
            .await
            .map(|_| ())
    }

    /// Deliver an event the journal ALREADY holds as pending — a work result
    /// journaled in the same transaction as its attempt's completion
    /// (`SIGNOFF-REPAIR.4.4.4.1`). The supplied operation and JSON must match the
    /// saved record even while offline. For a valid matching event, an
    /// unschedulable node defers rather than sends: the next reconcile can
    /// re-emit it with its original id and saved channel context. Missing context
    /// refuses at delivery, retaining the event for compatible-writer recovery.
    pub async fn deliver_journaled_event(
        &self,
        operation_id: &str,
        event_id: &str,
        payload: &Value,
    ) -> Result<EventDelivery, NodeError> {
        let (saved, original) = self
            .delivery_record(operation_id, event_id, payload)
            .await?;
        if !self.is_schedulable().await {
            return Ok(EventDelivery::Deferred);
        }
        let cursor = self.journal.last_acked_cursor().await?;
        self.deliver_saved(&saved, &original, cursor).await
    }

    /// Send one journaled event and settle it in the journal, acknowledged under
    /// `cursor`: the one path every send takes (the worker's, `emit_event`'s, and
    /// the reconcile's re-emission).
    ///
    /// A receipt is recorded, with the fold's refusal if it reports one
    /// (`SIGNOFF-REPAIR.4.4.2`). A PERMANENT refusal of the event itself
    /// ([`ChannelError::permanent_refusal`], `SIGNOFF-REPAIR.4.4.10.2`) is recorded
    /// the same way and ends the event's life: re-sending the same bytes can only
    /// be refused again, and doing so on every reconcile kept the node from ever
    /// becoming schedulable. Any other channel error leaves the event pending for
    /// the next reconcile (original id).
    async fn deliver_at(
        &self,
        operation_id: &str,
        event_id: &str,
        payload: &Value,
        cursor: i64,
    ) -> Result<EventDelivery, NodeError> {
        let (saved, original) = self
            .delivery_record(operation_id, event_id, payload)
            .await?;
        self.deliver_saved(&saved, &original, cursor).await
    }

    async fn delivery_record(
        &self,
        operation_id: &str,
        event_id: &str,
        payload: &Value,
    ) -> Result<(EventSummary, Value), NodeError> {
        let saved = self.journal.outgoing_event(event_id).await?;
        let original: Value = serde_json::from_str(&saved.payload)
            .map_err(|error| NodeError::MalformedJournal(error.to_string()))?;
        if saved.operation_id != operation_id || original != *payload {
            return Err(JournalError::EventConflict {
                event_id: event_id.to_owned(),
            }
            .into());
        }
        Ok((saved, original))
    }

    async fn deliver_saved(
        &self,
        saved: &EventSummary,
        payload: &Value,
        cursor: i64,
    ) -> Result<EventDelivery, NodeError> {
        let event_id = &saved.event_id;
        let version = saved
            .channel_version
            .ok_or_else(|| NodeError::UnversionedEvent {
                event_id: event_id.clone(),
            })?;
        let delivery = match self
            .channel
            .send_event_at_version(version, event_id, &saved.operation_id, payload)
            .await
        {
            Ok(receipt) => {
                self.record_refusal(event_id, &receipt).await?;
                EventDelivery::Delivered
            }
            Err(e) => {
                let Some((code, message)) = e.permanent_refusal() else {
                    return Err(NodeError::Channel(e));
                };
                eprintln!(
                    "node: {} — the control plane REFUSED event {event_id} for good: {code} \
                     ({message}); journaled, and not offered again",
                    self.node_id
                );
                self.journal
                    .record_event_refusal(event_id, code, message)
                    .await?;
                EventDelivery::Refused
            }
        };
        self.journal
            .acknowledge_event(event_id, &cursor.to_string(), UtcTimestamp::now())
            .await?;
        Ok(delivery)
    }

    /// Journal the server's refusal of a work result, when its receipt reports
    /// one (`SIGNOFF-REPAIR.4.4.2`), and say so on the log: the event was
    /// received, the work did not land.
    async fn record_refusal(
        &self,
        event_id: &str,
        receipt: &EventReceipt,
    ) -> Result<(), NodeError> {
        if let Some(refused) = &receipt.refused {
            eprintln!(
                "node: {} — the server REFUSED the result in event {event_id}: {} ({})",
                self.node_id, refused.code, refused.message
            );
            self.journal
                .record_event_refusal(event_id, &refused.code, &refused.message)
                .await?;
        }
        Ok(())
    }
}

/// `SIGNOFF-REPAIR.4.2.9` — `Node::open` wires the channel's identity sink to
/// the SAME two files `rb-node` loads at start, so a rotation survives a
/// restart.
///
/// The pairing is the whole point: `rb-node`'s `load_workload_identity` reads
/// `cert.der` and `key.der` beside the journal, and until this leaf nothing ever
/// rewrote them after enrollment. A control that checked only "a sink fires"
/// would not have caught a sink writing to the wrong place.
#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod rotated_identity_survives_restart {
    use super::*;
    use reasonbraid_core::fixture::Fixture;

    fn key() -> rcgen::KeyPair {
        rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("a test key")
    }

    fn certificate(key: &rcgen::KeyPair) -> Vec<u8> {
        rcgen::CertificateParams::new(vec!["synthetic-node.invalid".into()])
            .unwrap()
            .self_signed(key)
            .unwrap()
            .der()
            .to_vec()
    }

    /// A fixture directory on the repository's own volume (§13), named by
    /// exclusive creation rather than by a clock.
    /// A fixture directory for one test, created exclusively on the repository's
    /// own volume and REMOVED when the test passes
    /// (`SIGNOFF-REPAIR.11.2.1.3.2.4`). ⚠️ The guard must be BOUND to a local.
    fn fixture_dir(name: &str) -> Fixture {
        Fixture::create("identity-persistence", name).expect("the fixture directory is new")
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[tokio::test]
    async fn a_rotation_rewrites_the_files_the_next_start_reads() {
        let fixture = fixture_dir("rotation");
        let dir = fixture.path();
        let journal = dir.join("node.db");
        let node = Node::open(
            &journal,
            "http://127.0.0.1:1",
            "nod_00000000-0000-7000-8000-000000000429".to_string(),
            vec![0x01, 0x02],
            key(),
        )
        .await
        .expect("open the node");

        // Nothing is written at open: the identity came FROM those files.
        assert!(
            !dir.join("cert.der").exists(),
            "opening a node writes no identity — it was handed one"
        );

        // The rotation the channel performs inside `handshake`, driven directly.
        let rotated_key = key();
        let rotated_key_der = rotated_key.serialize_der();
        let rotated_cert = certificate(&rotated_key);
        node.channel()
            .install_identity(rotated_cert.clone(), rotated_key);

        // THE INVARIANT: the two files the next start reads now hold the
        // ROTATED identity, byte for byte.
        assert_eq!(
            std::fs::read(dir.join("cert.der")).expect("cert.der was written"),
            rotated_cert,
            "the rotated certificate is on disk, in the file `rb-node` loads"
        );
        assert_eq!(
            std::fs::read(dir.join("key.der")).expect("key.der was written"),
            rotated_key_der,
            "and so is its key — a certificate without its key restores nothing"
        );
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[tokio::test]
    async fn rotation_replaces_identity_privately_without_overwriting_hard_links() {
        use std::os::unix::fs::PermissionsExt;

        let fixture = fixture_dir("private-replacement");
        for name in ["cert.der", "key.der"] {
            let path = fixture.join(name);
            std::fs::write(&path, b"previous identity").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666)).unwrap();
            std::fs::hard_link(&path, fixture.join(format!("old-{name}"))).unwrap();
        }
        let node = Node::open(
            fixture.join("node.db"),
            "http://127.0.0.1:1",
            "nod_00000000-0000-7000-8000-000000000429".to_string(),
            vec![1, 2],
            key(),
        )
        .await
        .unwrap();
        let new_key = key();
        let new_der = new_key.serialize_der();
        let new_cert = certificate(&new_key);
        node.channel().install_identity(new_cert.clone(), new_key);
        for (name, bytes) in [("cert.der", &new_cert[..]), ("key.der", &new_der[..])] {
            assert_eq!(std::fs::read(fixture.join(name)).unwrap(), bytes);
            assert_eq!(
                std::fs::read(fixture.join(format!("old-{name}"))).unwrap(),
                b"previous identity",
                "replace {name}, never truncate a potentially shared inode"
            );
            assert_eq!(
                std::fs::metadata(fixture.join(name))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600,
                "{name} is private even when its previous inode was not"
            );
        }
        assert!(
            std::fs::read_dir(fixture.path()).unwrap().all(|entry| {
                !entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".rb-identity-")
            }),
            "successful publication leaves no secret staging files"
        );
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[tokio::test]
    async fn rotation_refuses_symlinks_without_touching_either_target() {
        use std::os::unix::fs::symlink;

        let mut failures = Vec::new();
        for name in ["cert.der", "key.der"] {
            let fixture = fixture_dir("redirected-rotation");
            let target = fixture.join("unrelated-file");
            std::fs::write(&target, b"keep this file").unwrap();
            symlink(&target, fixture.join(name)).unwrap();
            let node = Node::open(
                fixture.join("node.db"),
                "http://127.0.0.1:1",
                "nod_00000000-0000-7000-8000-000000000429".to_string(),
                vec![1, 2],
                key(),
            )
            .await
            .unwrap();
            let fresh_key = key();
            node.channel()
                .install_identity(certificate(&fresh_key), fresh_key);
            if std::fs::read(target).unwrap() != b"keep this file" {
                failures.push(name);
            }
            let other = if name == "cert.der" {
                "key.der"
            } else {
                "cert.der"
            };
            assert!(
                !fixture.join(other).exists(),
                "refuse before publishing either file"
            );
        }
        assert!(
            failures.is_empty(),
            "rotation followed symlinks: {failures:?}"
        );
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn rotation_refuses_an_acl_before_writing_any_identity() {
        let fixture = fixture_dir("acl-rotation");
        assert!(std::process::Command::new("/bin/chmod")
            .args(["+a", "everyone allow read,file_inherit,directory_inherit"])
            .arg(fixture.path())
            .status()
            .unwrap()
            .success());
        let node = Node::open(
            fixture.join("node.db"),
            "http://127.0.0.1:1",
            "nod_00000000-0000-7000-8000-000000000429".to_string(),
            vec![1, 2],
            key(),
        )
        .await
        .unwrap();
        let fresh_key = key();
        node.channel()
            .install_identity(certificate(&fresh_key), fresh_key);
        assert!(!fixture.join("cert.der").exists());
        assert!(!fixture.join("key.der").exists());
    }
}

#[cfg(unix)]
pub use host_admission::{
    HostCallControl, HostControlCreateError, HostControlReady, HostFixtureConfig,
    HostFixturePrepareError, HostSystemSourceConfig, PreparedHostFixture,
    SystemSourceWorkerSources, HOST_CONTROL_FRAME_BYTES,
};

#[cfg(unix)]
pub use host_admission::{
    HostFixtureCompletion, HostFixtureProcessError, HostFixtureWorker, StoppedHostFixture,
};
