//! Request mailbox-triggered Codex turns and retain their dispatch outcome.

use super::{
    events::{can_reconnect, receive_mail, SubscriptionEvent, SubscriptionMode},
    listener_path, mailbox_read_error, message_endpoint, role_mailbox,
    session::{read_input, wake, Pairing, Unavailable, PROBE_TIMEOUT},
    wake::{candidate_page, WakeGrantHold},
    wake_receipt::index::{Index, SettledMessages},
};
use crate::{state_store::MailboxRecord, ApiClient, CliError, Config, StateFile};
use reasonbraid_core::{AgentRoleId, MailboxMessageRef, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{sync::Notify, time};
use uuid::Uuid;

const WAKE_RECHECK: Duration = Duration::from_secs(2);
const QUOTA_OBSERVATION_RECHECK_MS: i64 = 30_000;
const QUOTA_STATUS_FRESHNESS_MS: i64 = 60_000;

pub(super) mod managed;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Grant<P = Pairing> {
    pairing: P,
    senders: Vec<AgentRoleId>,
    kinds: Vec<String>,
    since: UtcTimestamp,
    expires_at: UtcTimestamp,
    #[serde(default)]
    paused: bool,
}

impl Grant {
    fn read() -> Result<Self, CliError> {
        let invalid = || {
            CliError::usage(
                "Supply an authorized Codex mailbox wake grant as JSON on standard input.".into(),
            )
        };
        let grant: Self = read_input(invalid)?;
        (grant.pairing.is_valid() && grant.valid_policy())
            .then_some(grant)
            .ok_or_else(invalid)
    }

    fn active(&self) -> bool {
        self.hold_reason(UtcTimestamp::now()).is_none()
    }

    fn hold_reason(&self, now: UtcTimestamp) -> Option<WakeGrantHold> {
        WakeGrantHold::for_window(self.paused, self.since, self.expires_at, now)
    }

    fn reserves_binding(&self, now: UtcTimestamp) -> bool {
        !self.paused && now < self.expires_at
    }

    fn validate_role(&self, role_id: &str) -> Result<(), CliError> {
        if role_id != self.pairing.role_id.to_string() {
            return Err(CliError::usage(
                "The saved mailbox role differs from the authorized Codex pairing.".into(),
            ));
        }
        Ok(())
    }

    fn retry_scope(&self) -> String {
        let scope = json!([
            self.pairing.role_id,
            self.pairing.thread_id,
            self.since,
            self.expires_at,
            self.senders,
            self.kinds
        ]);
        format!("{:x}", Sha256::digest(scope.to_string()))
    }
}

impl<P> Grant<P> {
    fn valid_policy(&self) -> bool {
        !self.senders.is_empty()
            && !self.kinds.is_empty()
            && self.since < self.expires_at
            && self.kinds.iter().all(|kind| {
                matches!(
                    kind.as_str(),
                    "question" | "bug_report" | "feature_request" | "reply" | "other"
                )
            })
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
    pending: Option<Wake>,
    settled: SettledMessages,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_wake: Option<WakeObservation>,
}

impl Ledger {
    fn quota_status(&self, grant: &Grant, now: UtcTimestamp) -> Option<Value> {
        let pending = self.pending.as_ref()?;
        let scope = grant.retry_scope();
        if pending.retry_scope.as_deref() != Some(scope.as_str()) {
            return None;
        }
        pending.quota_observation.as_ref()?.public_view(now)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WakeObservation {
    message_id: MailboxMessageRef,
    client_id: String,
    turn: wake::TerminalTurn,
    read_status: Option<NotificationRead>,
}

#[derive(Deserialize, Serialize)]
struct NotificationRead {
    #[serde(deserialize_with = "Deserialize::deserialize")]
    opened_at: Option<UtcTimestamp>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    acknowledged_at: Option<UtcTimestamp>,
    expired: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Wake {
    message_id: MailboxMessageRef,
    client_id: String,
    submitted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retry_scope: Option<String>,
    #[serde(default)]
    retried: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quota_observation: Option<QuotaObservation>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct QuotaObservation {
    checked_at: UtcTimestamp,
    denial: Option<wake::QuotaDenial>,
    #[serde(default)]
    current_denial: bool,
}

impl QuotaObservation {
    fn public_view(&self, now: UtcTimestamp) -> Option<Value> {
        let fresh = self.checked_at <= now
            && self
                .checked_at
                .checked_add_millis(QUOTA_STATUS_FRESHNESS_MS)
                .is_some_and(|expires| now < expires);
        let denial = self
            .denial
            .as_ref()
            .filter(|_| self.current_denial && fresh)?;
        Some(json!({
            "state": "observed",
            "reason": "usage_limit_exceeded",
            "observed_at": self.checked_at,
            "window_reset_at": denial.window_reset(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_quota_observation_expires_and_excludes_the_account() {
        let now: UtcTimestamp = "2026-12-08T10:30:00Z".parse().unwrap();
        let reset = now.checked_add_millis(120_000).unwrap();
        let mut observed: QuotaObservation = serde_json::from_value(json!({
            "checked_at": now,
            "current_denial": true,
            "denial": {"account_digest":"private-digest", "window_reset_at":reset.unix_seconds()},
        }))
        .unwrap();
        assert_eq!(
            observed.public_view(now).unwrap(),
            json!({
                "state":"observed", "reason":"usage_limit_exceeded", "observed_at":now,
                "window_reset_at":reset,
            })
        );
        assert!(observed
            .public_view(now.checked_add_millis(QUOTA_STATUS_FRESHNESS_MS).unwrap())
            .is_none());
        assert!(observed
            .public_view(now.checked_add_millis(-1).unwrap())
            .is_none());
        observed.current_denial = false;
        assert!(observed.public_view(now).is_none());
    }

    #[test]
    fn codex_receipt_migration_preserves_quota_hold_and_recovers_settlement() {
        let path = crate::state_store::mailbox_workspace_root()
            .unwrap()
            .join("target/cli-wake-receipt-tests")
            .join(Uuid::now_v7().to_string());
        let old = MailboxMessageRef::new("msg_legacy_settled").unwrap();
        let current = MailboxMessageRef::new("msg_quota_held").unwrap();
        let pending = json!({
            "message_id": current,
            "client_id": Uuid::now_v7().to_string(),
            "submitted": true,
            "retry_scope": "a".repeat(64),
            "retried": true,
            "quota_observation": {
                "checked_at": "2026-12-08T10:00:00Z",
                "denial": { "account_digest": "b".repeat(64), "window_reset_at": null },
                "current_denial": true,
            },
        });
        let receipt = ReceiptStore::open(&path).unwrap();
        receipt
            .record
            .publish(
                &serde_json::to_vec(&json!({
                    "pending": pending,
                    "settled": [old],
                }))
                .unwrap(),
            )
            .unwrap();

        let loaded = receipt.load().unwrap();
        assert_eq!(serde_json::to_value(&loaded.pending).unwrap(), pending);
        assert!(receipt.contains(&old).unwrap());
        assert!(!receipt.contains(&current).unwrap());
        let version = serde_json::to_value(&loaded.settled).unwrap();
        assert_eq!(version, "indexed_v1");
        assert!(serde_json::from_value::<Vec<MailboxMessageRef>>(version).is_err());
        receipt.settled().record_message(&current).unwrap();
        drop(receipt);

        let receipt = ReceiptStore::open(&path).unwrap();
        assert!(receipt.load().unwrap().pending.is_none());
        assert!(receipt.contains(&old).unwrap());
        assert!(receipt.contains(&current).unwrap());
        assert!(receipt.load().unwrap().pending.is_none());
        drop(receipt);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn codex_receipt_recovers_terminal_observation_before_index_write() {
        let path = crate::state_store::mailbox_workspace_root()
            .unwrap()
            .join("target/cli-wake-receipt-tests")
            .join(Uuid::now_v7().to_string());
        let message = MailboxMessageRef::new("msg_interrupted").unwrap();
        let client_id = Uuid::now_v7().to_string();
        let pending = json!({"message_id":message, "client_id":client_id, "submitted":true});
        let last_wake = json!({
            "message_id": message,
            "client_id": client_id,
            "turn": {"id":"wake-turn", "status":"interrupted"},
            "read_status": {"opened_at":"2026-12-15T10:00:00Z",
                            "acknowledged_at":null, "expired":false},
        });
        let receipt = ReceiptStore::open(&path).unwrap();
        for interrupted_client in ["different-client", &client_id] {
            let mut observed = last_wake.clone();
            observed["client_id"] = json!(interrupted_client);
            receipt
                .record
                .publish(
                    &serde_json::to_vec(&json!({
                        "pending": pending, "settled": "indexed_v1", "last_wake": observed,
                    }))
                    .unwrap(),
                )
                .unwrap();
            let matches = interrupted_client == client_id;
            let loaded = receipt.load().unwrap();
            assert_eq!(loaded.pending.is_none(), matches);
            assert_eq!(receipt.contains(&message).unwrap(), matches);
            assert_eq!(serde_json::to_value(loaded.last_wake).unwrap(), observed);
        }
        drop(receipt);

        let receipt = ReceiptStore::open(&path).unwrap();
        let loaded = receipt.load().unwrap();
        assert!(loaded.pending.is_none());
        assert!(receipt.contains(&message).unwrap());
        assert_eq!(serde_json::to_value(loaded.last_wake).unwrap(), last_wake);
        drop(receipt);
        std::fs::remove_dir_all(path).unwrap();
    }
}

struct ReceiptStore {
    record: MailboxRecord,
}

impl ReceiptStore {
    fn open(path: &Path) -> Result<Self, CliError> {
        Ok(Self {
            record: MailboxRecord::open(path)?,
        })
    }

    fn settled(&self) -> Index<'_> {
        Index::new(self.record.scope(), "settled-index")
    }

    fn load(&self) -> Result<Ledger, CliError> {
        let mut ledger: Ledger = self
            .record
            .load()?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid Codex wake receipt ledger.".into()))
            })
            .transpose()?
            .unwrap_or_default();
        let migrated = ledger.settled.migrate(self.settled())?;
        if let Some(pending) = &ledger.pending {
            // Recover an observation saved before its duplicate-suppression index entry.
            if ledger.last_wake.as_ref().is_some_and(|last| {
                last.message_id == pending.message_id && last.client_id == pending.client_id
            }) {
                self.settled().record_message(&pending.message_id)?;
            }
        }
        let completed = ledger
            .pending
            .as_ref()
            .map(|pending| self.contains(&pending.message_id))
            .transpose()?
            .unwrap_or(false);
        if completed {
            ledger.pending = None;
        }
        if migrated || completed {
            self.save(&ledger)?;
        }
        Ok(ledger)
    }

    fn save(&self, ledger: &Ledger) -> Result<(), CliError> {
        let bytes = serde_json::to_vec(ledger).map_err(|_| {
            CliError::state("Could not encode the Codex wake receipt ledger.".into())
        })?;
        self.record.publish(&bytes)
    }

    fn contains(&self, message: &MailboxMessageRef) -> Result<bool, CliError> {
        self.settled().contains_message(message)
    }

    fn settle(&self, ledger: &Ledger, message: &MailboxMessageRef) -> Result<(), CliError> {
        // A restart can clear the pending slot from this durable settlement.
        self.settled().record_message(message)?;
        self.save(ledger)
    }

    fn record_terminal(
        &self,
        ledger: &mut Ledger,
        pending: Wake,
        turn: wake::TerminalTurn,
        read_status: Option<NotificationRead>,
    ) -> Result<(), CliError> {
        let message_id = pending.message_id.clone();
        ledger.last_wake = Some(WakeObservation {
            message_id: message_id.clone(),
            client_id: pending.client_id.clone(),
            turn,
            read_status,
        });
        ledger.pending = Some(pending);
        self.save(ledger)?;
        ledger.pending = None;
        self.settle(ledger, &message_id)
    }
}

async fn candidate(
    api: &ApiClient,
    role: &str,
    grant: &Grant,
    receipts: &ReceiptStore,
    wanted: Option<&MailboxMessageRef>,
) -> Result<Option<MailboxMessageRef>, CliError> {
    let senders = grant.senders.iter().map(ToString::to_string).collect();
    let mut after = None;
    let mut seen = HashSet::new();
    while grant.active() {
        let page = candidate_page(
            api,
            role,
            &senders,
            &grant.kinds,
            grant.since,
            200,
            after.as_deref(),
        )
        .await?;
        for message in page.message_ids {
            if wanted.is_none_or(|wanted| wanted == &message) && !receipts.contains(&message)? {
                return Ok(Some(message));
            }
        }
        let Some(next) = page.next else { break };
        if !seen.insert(next.clone()) {
            return Err(CliError::Malformed("Repeated mailbox wake cursor.".into()));
        }
        after = Some(next);
    }
    Ok(None)
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    InactiveGrant,
    WaitingForMail,
    ThreadHeld,
    Submitted,
    Pending,
    Unconfirmed,
    QuotaHeld,
    DaemonUnavailable,
    DaemonLaunchUnavailable,
    MailboxUnavailable,
    DispatchUnavailable,
}

impl Status {
    fn json(self) -> String {
        json!({"status": self}).to_string()
    }

    fn write(self, output: &mut impl io::Write) -> Result<(), CliError> {
        writeln!(output, "{}", self.json())
            .and_then(|_| output.flush())
            .map_err(|error| CliError::state(format!("Could not write Codex wake status: {error}")))
    }

    fn should_recheck(self) -> bool {
        !matches!(self, Self::InactiveGrant | Self::WaitingForMail)
    }
}

enum CheckError {
    Harness(Unavailable),
    Cli(CliError),
}

impl From<Unavailable> for CheckError {
    fn from(error: Unavailable) -> Self {
        Self::Harness(error)
    }
}

impl From<CliError> for CheckError {
    fn from(error: CliError) -> Self {
        Self::Cli(error)
    }
}

impl CheckError {
    fn retry_status(&self) -> Option<Status> {
        match self {
            Self::Harness(Unavailable::Connection | Unavailable::Timeout) => {
                Some(Status::DaemonUnavailable)
            }
            Self::Cli(error) if can_reconnect(error) => Some(Status::MailboxUnavailable),
            _ => None,
        }
    }

    fn into_cli(self, api: &ApiClient) -> CliError {
        match self {
            Self::Harness(reason) => CliError::usage(format!(
                "Could not confirm the paired Codex wake ({}).",
                reason.label()
            )),
            Self::Cli(error) => mailbox_read_error(api, error),
        }
    }
}

struct WakeTarget {
    api: ApiClient,
    role: String,
    grant: Grant,
    receipt: PathBuf,
}

impl WakeTarget {
    fn read(
        cfg: &Config,
        state: &StateFile,
        selected_role: Option<&str>,
        explicit_server: bool,
    ) -> Result<Self, CliError> {
        let grant = Grant::read()?;
        let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
        grant.validate_role(&role.id)?;
        let receipt = receipt_path(&listener_path(cfg, &api, &role), &grant);
        Ok(Self {
            api,
            role: role.id,
            grant,
            receipt,
        })
    }
}

fn receipt_path(binding: &Path, grant: &Grant) -> PathBuf {
    let scope = format!(
        "{:x}",
        Sha256::digest(json!(["codex", grant.pairing.thread_id]).to_string())
    );
    binding.join("wake-receipts").join(scope)
}

fn read_ledger(binding: &Path, grant: &Grant) -> Option<Ledger> {
    let bytes = MailboxRecord::read_current(&receipt_path(binding, grant))
        .ok()
        .flatten()?;
    serde_json::from_slice(&bytes).ok()
}

async fn notification_read(
    api: &ApiClient,
    role: &str,
    message: &MailboxMessageRef,
) -> Option<NotificationRead> {
    let endpoint = message_endpoint(api, message, "read-status").ok()?;
    let request = async {
        let response = api
            .http
            .get(endpoint)
            .header(crate::PRINCIPAL_HEADER, role)
            .send()
            .await?;
        api.parse(response).await
    };
    let response = time::timeout(PROBE_TIMEOUT, request).await.ok()?.ok()?;
    if response["message_id"].as_str() != Some(message.as_str()) {
        return None;
    }
    NotificationRead::deserialize(&response).ok()
}

async fn attempt(
    api: &ApiClient,
    role: &str,
    grant: &Grant,
    receipts: &ReceiptStore,
    admitted: impl Fn() -> Result<bool, CliError>,
) -> Result<Status, CheckError> {
    if !grant.active() {
        return Ok(Status::InactiveGrant);
    }
    let mut ledger = receipts.load()?;
    let scope = grant.retry_scope();
    let mut retry = None;
    if let Some(mut pending) = ledger.pending.take() {
        let allow_retry =
            !pending.retried && pending.retry_scope.as_deref() == Some(scope.as_str());
        let observe_quota = allow_retry
            && pending.quota_observation.as_ref().is_none_or(|observed| {
                observed
                    .checked_at
                    .checked_add_millis(QUOTA_OBSERVATION_RECHECK_MS)
                    .is_some_and(|next| next <= UtcTimestamp::now())
            });
        let previous_denial = pending
            .quota_observation
            .as_ref()
            .and_then(|observation| observation.denial.as_ref());
        match wake::receipt_outcome(
            &grant.pairing,
            &pending.client_id,
            allow_retry,
            observe_quota,
            previous_denial,
        )
        .await?
        {
            wake::ReceiptOutcome::Unfinished if pending.submitted => return Ok(Status::Pending),
            wake::ReceiptOutcome::Unfinished => return Ok(Status::Unconfirmed),
            wake::ReceiptOutcome::QuotaHeld => return Ok(Status::QuotaHeld),
            wake::ReceiptOutcome::QuotaObserved(denial) => {
                let previous = pending
                    .quota_observation
                    .take()
                    .and_then(|observed| observed.denial);
                let current_denial = denial.as_ref().is_some_and(|latest| {
                    previous
                        .as_ref()
                        .is_none_or(|prior| prior.same_account(latest))
                });
                pending.quota_observation = Some(QuotaObservation {
                    checked_at: UtcTimestamp::now(),
                    denial: if current_denial { denial } else { previous },
                    current_denial,
                });
                ledger.pending = Some(pending);
                receipts.save(&ledger)?;
                return Ok(Status::QuotaHeld);
            }
            wake::ReceiptOutcome::Retry(proof) => {
                if matches!(&proof, wake::RetryProof::Quota { .. }) {
                    if let Some(observation) = pending.quota_observation.as_mut() {
                        observation.checked_at = UtcTimestamp::now();
                        observation.current_denial = false;
                    }
                    ledger.pending = Some(pending);
                    receipts.save(&ledger)?;
                    pending = ledger.pending.take().expect("the saved quota hold");
                }
                retry = Some((pending, proof));
            }
            wake::ReceiptOutcome::Terminal(turn) => {
                let read_status = notification_read(api, role, &pending.message_id).await;
                receipts.record_terminal(&mut ledger, pending, turn, read_status)?;
            }
        }
    }

    let wanted = retry.as_ref().map(|(pending, _)| &pending.message_id);
    let mut message_id = candidate(api, role, grant, receipts, wanted).await?;
    if !grant.active() {
        return Ok(Status::InactiveGrant);
    }
    if let Some((retired, _)) = retry.take_if(|_| message_id.is_none()) {
        if !admitted()? {
            return Ok(Status::InactiveGrant);
        }
        receipts.settle(&ledger, &retired.message_id)?;
        message_id = candidate(api, role, grant, receipts, None).await?;
    }
    let Some(message_id) = message_id else {
        return Ok(Status::WaitingForMail);
    };
    if !grant.active() || !admitted()? {
        return Ok(Status::InactiveGrant);
    }
    let proof = retry.as_ref().map(|(_, proof)| proof);
    let Some(prepared) = wake::prepare(&grant.pairing, proof).await? else {
        return Ok(Status::ThreadHeld);
    };
    if !grant.active() || !admitted()? {
        return Ok(Status::InactiveGrant);
    }

    // Keep the correlation ID on disk before asking Codex to enqueue the input.
    let client_id = Uuid::now_v7().to_string();
    let previous = retry.map(|(pending, _)| pending);
    ledger.pending = Some(Wake {
        message_id,
        client_id: client_id.clone(),
        submitted: false,
        retry_scope: Some(scope),
        retried: previous.is_some(),
        quota_observation: None,
    });
    receipts.save(&ledger)?;
    match prepared
        .enqueue(&grant.pairing, grant.expires_at, &client_id)
        .await
    {
        Ok(wake::Submission::Submitted) => {
            ledger.pending.as_mut().expect("the saved wake").submitted = true;
            receipts.save(&ledger)?;
            Ok(Status::Submitted)
        }
        Ok(wake::Submission::Held) => {
            ledger.pending = previous;
            receipts.save(&ledger)?;
            Ok(Status::ThreadHeld)
        }
        Ok(wake::Submission::Unconfirmed) => Ok(Status::Unconfirmed),
        Err(error) => {
            ledger.pending = previous;
            receipts.save(&ledger)?;
            Err(error.into())
        }
    }
}

pub async fn run_codex_wake(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let target = WakeTarget::read(cfg, state, selected_role, explicit_server)?;
    if !target.grant.active() {
        return Ok(Status::InactiveGrant.json());
    }
    let receipts = ReceiptStore::open(&target.receipt)?;
    attempt(&target.api, &target.role, &target.grant, &receipts, || {
        Ok(true)
    })
    .await
    .map(Status::json)
    .map_err(|error| error.into_cli(&target.api))
}

/// Keep one watcher and receipt writer for this saved role and paired thread.
pub async fn run_codex_wake_watch(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    output: &mut impl io::Write,
) -> Result<(), CliError> {
    let target = WakeTarget::read(cfg, state, selected_role, explicit_server)?;
    if !target.grant.active() {
        return Status::InactiveGrant.write(output);
    }
    let receipts = ReceiptStore::open(&target.receipt)?;
    let arrivals = Notify::new();
    let stream = receive_mail(
        &target.api,
        &target.role,
        SubscriptionMode::Continuous,
        |event| {
            if matches!(event, SubscriptionEvent::Inbox { .. }) {
                arrivals.notify_one();
            }
            Ok(false)
        },
    );

    tokio::select! {
        result = stream => {
            result?;
            Err(CliError::state("Codex wake mailbox subscription ended unexpectedly.".into()))
        }
        result = watch_wakes(&target, &receipts, &arrivals, output) => result,
    }
}

async fn watch_wakes(
    target: &WakeTarget,
    receipts: &ReceiptStore,
    arrivals: &Notify,
    output: &mut impl io::Write,
) -> Result<(), CliError> {
    let mut previous: Option<Status> = None;
    while let Some(remaining) = target
        .grant
        .expires_at
        .checked_duration_since(UtcTimestamp::now())
    {
        let next_check = async {
            if previous.is_some_and(Status::should_recheck) {
                time::sleep(WAKE_RECHECK).await;
            } else {
                arrivals.notified().await;
            }
        };
        if time::timeout(remaining, next_check).await.is_err() {
            break;
        }
        let status = match attempt(&target.api, &target.role, &target.grant, receipts, || {
            Ok(true)
        })
        .await
        {
            Ok(status) => status,
            Err(error) => error
                .retry_status()
                .ok_or_else(|| error.into_cli(&target.api))?,
        };
        if status == Status::InactiveGrant {
            break;
        }
        if previous != Some(status) || status == Status::Submitted {
            status.write(output)?;
        }
        previous = Some(status);
    }
    Status::InactiveGrant.write(output)
}
