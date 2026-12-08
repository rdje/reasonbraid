//! Request mailbox-triggered Codex turns and retain their dispatch outcome.

use super::{
    events::{can_reconnect, receive_mail, SubscriptionEvent, SubscriptionMode},
    listener_path, mailbox_read_error, role_mailbox,
    session::{read_input, wake, Pairing, Unavailable},
    wake::candidate_page,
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

#[derive(Deserialize, Serialize)]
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
        let now = UtcTimestamp::now();
        self.reserves_binding(now) && self.since <= now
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
    settled: Vec<MailboxMessageRef>,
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
mod quota_status_tests {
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
}

impl Ledger {
    fn load(record: &MailboxRecord) -> Result<Self, CliError> {
        record
            .load()?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid Codex wake receipt ledger.".into()))
            })
            .transpose()
            .map(Option::unwrap_or_default)
    }

    fn save(&self, record: &MailboxRecord) -> Result<(), CliError> {
        let bytes = serde_json::to_vec(self).map_err(|_| {
            CliError::state("Could not encode the Codex wake receipt ledger.".into())
        })?;
        record.publish(&bytes)
    }
}

async fn candidate(
    api: &ApiClient,
    role: &str,
    grant: &Grant,
    ledger: &Ledger,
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
        if let Some(message) = page
            .message_ids
            .into_iter()
            .find(|id| wanted.is_none_or(|wanted| wanted == id) && !ledger.settled.contains(id))
        {
            return Ok(Some(message));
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

fn quota_status(binding: &Path, grant: &Grant, now: UtcTimestamp) -> Option<Value> {
    let bytes = MailboxRecord::read_current(&receipt_path(binding, grant))
        .ok()
        .flatten()?;
    let pending = serde_json::from_slice::<Ledger>(&bytes).ok()?.pending?;
    let scope = grant.retry_scope();
    if pending.retry_scope.as_deref() != Some(scope.as_str()) {
        return None;
    }
    pending.quota_observation?.public_view(now)
}

async fn attempt(
    api: &ApiClient,
    role: &str,
    grant: &Grant,
    record: &MailboxRecord,
    admitted: impl Fn() -> Result<bool, CliError>,
) -> Result<Status, CheckError> {
    if !grant.active() {
        return Ok(Status::InactiveGrant);
    }
    let mut ledger = Ledger::load(record)?;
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
                ledger.save(record)?;
                return Ok(Status::QuotaHeld);
            }
            wake::ReceiptOutcome::Retry(proof) => {
                if matches!(&proof, wake::RetryProof::Quota { .. }) {
                    if let Some(observation) = pending.quota_observation.as_mut() {
                        observation.checked_at = UtcTimestamp::now();
                        observation.current_denial = false;
                    }
                    ledger.pending = Some(pending);
                    ledger.save(record)?;
                    pending = ledger.pending.take().expect("the saved quota hold");
                }
                retry = Some((pending, proof));
            }
            wake::ReceiptOutcome::Settled => {
                ledger.settled.push(pending.message_id);
                ledger.save(record)?;
            }
        }
    }

    let wanted = retry.as_ref().map(|(pending, _)| &pending.message_id);
    let mut message_id = candidate(api, role, grant, &ledger, wanted).await?;
    if !grant.active() {
        return Ok(Status::InactiveGrant);
    }
    if let Some((retired, _)) = retry.take_if(|_| message_id.is_none()) {
        if !admitted()? {
            return Ok(Status::InactiveGrant);
        }
        ledger.settled.push(retired.message_id);
        ledger.save(record)?;
        message_id = candidate(api, role, grant, &ledger, None).await?;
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
    ledger.save(record)?;
    match prepared
        .enqueue(&grant.pairing, grant.expires_at, &client_id)
        .await
    {
        Ok(wake::Submission::Submitted) => {
            ledger.pending.as_mut().expect("the saved wake").submitted = true;
            ledger.save(record)?;
            Ok(Status::Submitted)
        }
        Ok(wake::Submission::Held) => {
            ledger.pending = previous;
            ledger.save(record)?;
            Ok(Status::ThreadHeld)
        }
        Ok(wake::Submission::Unconfirmed) => Ok(Status::Unconfirmed),
        Err(error) => {
            ledger.pending = previous;
            ledger.save(record)?;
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
    let record = MailboxRecord::open(&target.receipt)?;
    attempt(&target.api, &target.role, &target.grant, &record, || {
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
    let record = MailboxRecord::open(&target.receipt)?;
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
        result = watch_wakes(&target, &record, &arrivals, output) => result,
    }
}

async fn watch_wakes(
    target: &WakeTarget,
    record: &MailboxRecord,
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
        let status = match attempt(&target.api, &target.role, &target.grant, record, || {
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
