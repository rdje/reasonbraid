//! Request one scoped mailbox turn from a saved Kimi Code CLI session.

use super::{
    kimi_cli, listener_path, role_mailbox,
    session::read_input,
    wake::{candidate_page, WakeGrantHold},
    wake_receipt::index::{Index, SettledMessages},
};
use crate::{state_store::MailboxRecord, ApiClient, CliError, Config, StateFile};
use reasonbraid_core::{AgentRoleId, MailboxMessageRef, UtcTimestamp};
use rustix::process::Pid;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    time::timeout,
};
use uuid::Uuid;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_TURN_SECONDS: u64 = 120;
const MAX_FRAME: u64 = 4 * 1024 * 1024;
const BUSY: &str = "Invalid request: another turn is already in progress";
const IN_USE: &str = "This session is in use by another Kimi Code CLI instance.";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Grant<Role = AgentRoleId> {
    role_id: Role,
    pub(super) session_id: String,
    kimi_home: PathBuf,
    senders: Vec<AgentRoleId>,
    kinds: Vec<String>,
    since: UtcTimestamp,
    expires_at: UtcTimestamp,
    #[serde(default)]
    paused: bool,
}

impl Grant {
    pub(super) fn read() -> Result<Self, CliError> {
        let invalid =
            || CliError::usage("Supply a scoped Kimi Code CLI wake grant on stdin.".into());
        let grant: Self = read_input(invalid)?;
        grant.validate()?;
        Ok(grant)
    }

    pub(super) fn validate_role(&self, role_id: &str) -> Result<(), CliError> {
        if self.role_id.to_string() != role_id {
            return Err(CliError::usage(
                "The wake grant identifies a different mailbox role.".into(),
            ));
        }
        Ok(())
    }

    pub(super) fn home(&self) -> Result<PathBuf, CliError> {
        workspace_home(&self.kimi_home)
    }

    pub(super) fn remaining(&self) -> Duration {
        self.remaining_at(UtcTimestamp::now()).unwrap_or_default()
    }

    pub(super) fn remaining_at(&self, now: UtcTimestamp) -> Result<Duration, WakeGrantHold> {
        if let Some(reason) =
            WakeGrantHold::for_window(self.paused, self.since, self.expires_at, now)
        {
            return Err(reason);
        }
        let remaining = self
            .expires_at
            .checked_duration_since(now)
            .ok_or(WakeGrantHold::Expired)?;
        Ok(remaining.min(Duration::from_secs(MAX_TURN_SECONDS)))
    }

    pub(super) fn reserves_binding(&self, now: UtcTimestamp) -> bool {
        !self.paused && now < self.expires_at
    }
}

impl<Role> Grant<Role> {
    pub(super) fn validate(&self) -> Result<(), CliError> {
        kimi_cli::validate_session_id(&self.session_id)?;
        if self.senders.is_empty()
            || self.kinds.is_empty()
            || self.since >= self.expires_at
            || self.kinds.iter().any(|kind| {
                !matches!(
                    kind.as_str(),
                    "other" | "question" | "bug_report" | "feature_request" | "reply"
                )
            })
        {
            return Err(CliError::usage(
                "Supply a scoped Kimi Code CLI wake grant on stdin.".into(),
            ));
        }
        Ok(())
    }
}

impl Grant<Option<AgentRoleId>> {
    pub(super) fn bind(self, role: &str) -> Result<Grant, CliError> {
        let role_id = role.parse().map_err(|_| {
            CliError::state("The saved Kimi enrollment has an invalid role ID.".into())
        })?;
        if self.role_id.is_some_and(|expected| expected != role_id) {
            return Err(CliError::usage(
                "The wake grant identifies a different mailbox role.".into(),
            ));
        }
        Ok(Grant {
            role_id,
            session_id: self.session_id,
            kimi_home: self.kimi_home,
            senders: self.senders,
            kinds: self.kinds,
            since: self.since,
            expires_at: self.expires_at,
            paused: self.paused,
        })
    }
}

fn workspace_home(relative: &Path) -> Result<PathBuf, CliError> {
    let invalid = || {
        CliError::usage(
            "Select an existing, ignored Kimi home directory on this worktree's volume.".into(),
        )
    };
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(invalid());
    }
    let root = crate::state_store::mailbox_workspace_root()?;
    let home = root.join(relative).canonicalize().map_err(|_| invalid())?;
    let metadata = home.metadata().map_err(|_| invalid())?;
    if home != root.join(relative)
        || !metadata.is_dir()
        || metadata.dev() != root.metadata().map_err(|_| invalid())?.dev()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o022 != 0
        || home
            .ancestors()
            .take_while(|path| *path != root)
            .any(|path| path.join(".git").symlink_metadata().is_ok())
    {
        return Err(invalid());
    }
    let mut git = std::process::Command::new("git");
    git.current_dir(&root)
        .args(["check-ignore", "-q", "--"])
        .arg(relative);
    for (name, _) in
        std::env::vars_os().filter(|(name, _)| name.as_encoded_bytes().starts_with(b"GIT_"))
    {
        git.env_remove(name);
    }
    let ignored = git.status().map_err(|_| invalid())?;
    if !ignored.success() {
        return Err(invalid());
    }
    Ok(home)
}

#[derive(Default, Deserialize, Serialize)]
struct Receipts {
    pending: Option<MailboxMessageRef>,
    settled: SettledMessages,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_resolution: Option<ResolvedReceipt>,
    #[serde(default)]
    completing: bool,
}

impl Receipts {
    fn read(record: &MailboxRecord) -> Result<Self, CliError> {
        let mut receipts: Self = record
            .load()?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid Kimi wake receipt record.".into()))
            })
            .transpose()
            .map(Option::unwrap_or_default)?;
        if receipts.pending_id.as_ref().is_some_and(|id| {
            receipts.pending.is_none()
                || !Uuid::parse_str(id).is_ok_and(|parsed| parsed.to_string() == *id)
        }) {
            return Err(CliError::state(
                "Invalid pending Kimi wake receipt ID.".into(),
            ));
        }
        let migrated = receipts.settled.migrate(settled_index(record))?;
        if receipts.completing {
            receipts.finish_completion(record)?;
        } else if migrated {
            receipts.save(record)?;
        }
        Ok(receipts)
    }

    fn save(&self, record: &MailboxRecord) -> Result<(), CliError> {
        let bytes = serde_json::to_vec(self)
            .map_err(|_| CliError::state("Could not encode the Kimi wake receipts.".into()))?;
        record.publish(&bytes)
    }

    fn clear_pending(&mut self) {
        self.pending = None;
        self.pending_id = None;
        self.completing = false;
    }

    fn complete(&mut self, record: &MailboxRecord) -> Result<(), CliError> {
        // Keep the pending ID and any manual resolution until the exact
        // message key has been recorded. A restart can finish this write.
        self.completing = true;
        self.save(record)?;
        self.finish_completion(record)
    }

    fn finish_completion(&mut self, record: &MailboxRecord) -> Result<(), CliError> {
        let message = self
            .pending
            .as_ref()
            .ok_or_else(|| CliError::state("No pending Kimi wake to complete.".into()))?;
        settled_index(record).record_message(message)?;
        self.clear_pending();
        self.save(record)
    }
}

fn settled_index(record: &MailboxRecord) -> Index<'_> {
    Index::new(record.scope(), "settled-index")
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum KimiReceiptOutcome {
    Completed,
    NotSubmitted,
}

pub enum KimiReceiptAction {
    Prepare,
    Resolve {
        id: Uuid,
        outcome: KimiReceiptOutcome,
    },
}

#[derive(Deserialize, Serialize)]
struct ResolvedReceipt {
    receipt_id: String,
    message_id: MailboxMessageRef,
    outcome: KimiReceiptOutcome,
    resolved_at: UtcTimestamp,
}

impl ResolvedReceipt {
    fn response(&self) -> String {
        json!({
            "status": "resolved",
            "receipt_id": self.receipt_id,
            "message_id": self.message_id,
            "outcome": self.outcome,
            "resolved_at": self.resolved_at,
        })
        .to_string()
    }
}

fn receipt_path(path: &Path, session: &str) -> PathBuf {
    path.join("kimi-wake-receipts").join(session)
}

pub(super) fn reconcile(
    path: &Path,
    session: &str,
    action: KimiReceiptAction,
    authorize: impl Fn() -> Result<(), CliError>,
) -> Result<String, CliError> {
    let record = MailboxRecord::open_with_observers(&receipt_path(path, session))?;
    authorize()?;
    let mut receipts = Receipts::read(&record)?;
    match action {
        KimiReceiptAction::Prepare => {
            let Some(message) = &receipts.pending else {
                return Ok(json!({"status":"idle"}).to_string());
            };
            if receipts.pending_id.is_none() {
                receipts.pending_id = Some(Uuid::now_v7().to_string());
                receipts.save(&record)?;
            }
            Ok(json!({
                "status": "pending",
                "receipt_id": receipts.pending_id,
                "message_id": message,
            })
            .to_string())
        }
        KimiReceiptAction::Resolve { id, outcome } => {
            let id = id.to_string();
            if let Some(previous) = &receipts.last_resolution {
                if previous.receipt_id == id {
                    if previous.outcome != outcome {
                        return Err(CliError::usage(
                            "This receipt already has a different outcome.".into(),
                        ));
                    }
                    return Ok(previous.response());
                }
            }
            let matching =
                || CliError::usage("No matching pending wake receipt in this session.".into());
            if receipts.pending_id.as_deref() != Some(id.as_str()) {
                return Err(matching());
            }
            let message_id = receipts.pending.clone().ok_or_else(matching)?;
            let resolved = ResolvedReceipt {
                receipt_id: id,
                message_id,
                outcome,
                resolved_at: UtcTimestamp::now(),
            };
            let response = resolved.response();
            receipts.last_resolution = Some(resolved);
            if outcome == KimiReceiptOutcome::Completed {
                receipts.complete(&record)?;
            } else {
                receipts.clear_pending();
                receipts.save(&record)?;
            }
            Ok(response)
        }
    }
}

#[cfg(test)]
mod receipt_tests {
    use super::*;

    #[test]
    fn kimi_receipt_migration_finishes_saved_resolution_and_preserves_retry() {
        let path = crate::state_store::mailbox_workspace_root()
            .unwrap()
            .join("target/cli-wake-receipt-tests")
            .join(Uuid::now_v7().to_string());
        let session = "fixture";
        let receipt_path = receipt_path(&path, session);
        let old = MailboxMessageRef::new("msg_kimi_settled_legacy").unwrap();
        let pending = MailboxMessageRef::new("msg_kimi_pending").unwrap();
        let receipt_id = Uuid::now_v7();
        let record = MailboxRecord::open(&receipt_path).unwrap();
        record
            .publish(
                &serde_json::to_vec(&json!({
                    "pending": pending,
                    "pending_id": receipt_id.to_string(),
                    "settled": [old],
                }))
                .unwrap(),
            )
            .unwrap();
        let mut receipts = Receipts::read(&record).unwrap();
        assert_eq!(receipts.pending.as_ref(), Some(&pending));
        assert_eq!(receipts.pending_id, Some(receipt_id.to_string()));
        assert!(settled_index(&record).contains_message(&old).unwrap());
        assert!(!settled_index(&record).contains_message(&pending).unwrap());
        let version = serde_json::to_value(&receipts.settled).unwrap();
        assert!(serde_json::from_value::<HashSet<MailboxMessageRef>>(version).is_err());

        let resolved = ResolvedReceipt {
            receipt_id: receipt_id.to_string(),
            message_id: pending.clone(),
            outcome: KimiReceiptOutcome::Completed,
            resolved_at: UtcTimestamp::now(),
        };
        let expected = resolved.response();
        receipts.last_resolution = Some(resolved);
        receipts.completing = true;
        receipts.save(&record).unwrap();
        drop(record);

        let resolve = |id, outcome| {
            reconcile(
                &path,
                session,
                KimiReceiptAction::Resolve { id, outcome },
                || Ok(()),
            )
        };
        assert_eq!(
            resolve(receipt_id, KimiReceiptOutcome::Completed).unwrap(),
            expected
        );
        assert!(resolve(receipt_id, KimiReceiptOutcome::NotSubmitted).is_err());

        let record = MailboxRecord::open(&receipt_path).unwrap();
        let mut receipts = Receipts::read(&record).unwrap();
        assert!(receipts.pending.is_none() && !receipts.completing);
        assert!(settled_index(&record).contains_message(&pending).unwrap());
        let automatic = MailboxMessageRef::new("msg_kimi_automatic").unwrap();
        receipts.pending = Some(automatic.clone());
        receipts.pending_id = Some(Uuid::now_v7().to_string());
        receipts.complete(&record).unwrap();
        assert_eq!(
            receipts.last_resolution.as_ref().unwrap().response(),
            expected
        );

        let retry = MailboxMessageRef::new("msg_kimi_retry").unwrap();
        let retry_id = Uuid::now_v7();
        receipts.pending = Some(retry.clone());
        receipts.pending_id = Some(retry_id.to_string());
        receipts.save(&record).unwrap();
        drop(record);
        let retried = resolve(retry_id, KimiReceiptOutcome::NotSubmitted).unwrap();
        assert_eq!(
            resolve(retry_id, KimiReceiptOutcome::NotSubmitted).unwrap(),
            retried
        );

        let record = MailboxRecord::open(&receipt_path).unwrap();
        assert!(Receipts::read(&record).unwrap().pending.is_none());
        assert!(settled_index(&record).contains_message(&automatic).unwrap());
        assert!(!settled_index(&record).contains_message(&retry).unwrap());
        drop(record);
        std::fs::remove_dir_all(path).unwrap();
    }
}

struct Acp {
    process: Child,
    group: Option<Pid>,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Status {
    InactiveGrant,
    WaitingForMail,
    SessionHeld,
    HarnessUnavailable,
    DispatchUnavailable,
    DispatchRetrying,
    DispatchRetryExhausted,
    ApprovalRequired,
    Unconfirmed,
    Completed,
}

impl Status {
    fn json(self) -> String {
        json!({"status":self}).to_string()
    }
}

pub(super) enum DispatchError {
    CandidateLookup(CliError),
    Other(CliError),
}

impl DispatchError {
    fn into_source(self) -> CliError {
        match self {
            Self::CandidateLookup(error) | Self::Other(error) => error,
        }
    }
}

impl From<CliError> for DispatchError {
    fn from(error: CliError) -> Self {
        Self::Other(error)
    }
}

impl Acp {
    fn launch(
        home: &Path,
        workspace: &Path,
        cfg: &Config,
        base: &str,
        managed: bool,
    ) -> Result<Self, Status> {
        let mut command = Command::new("kimi");
        command
            .arg("acp")
            .current_dir(workspace)
            .env("KIMI_CODE_HOME", home)
            .env("KIMI_CODE_NO_AUTO_UPDATE", "1")
            .env("REASONBRAID_CLI_STATE", &cfg.state_dir)
            .env("REASONBRAID_SERVER", base)
            .env_remove("REASONBRAID_KIMI_LAUNCH_ID")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if managed {
            command.process_group(0);
        }
        let mut process = command.spawn().map_err(|_| Status::HarnessUnavailable)?;
        let stdin = process.stdin.take().ok_or(Status::HarnessUnavailable)?;
        let stdout = BufReader::new(process.stdout.take().ok_or(Status::HarnessUnavailable)?);
        let group = if managed {
            let group = process
                .id()
                .and_then(|id| i32::try_from(id).ok())
                .and_then(Pid::from_raw)
                .ok_or(Status::HarnessUnavailable)?;
            Some(group)
        } else {
            None
        };
        Ok(Self {
            process,
            group,
            stdin: Some(stdin),
            stdout,
        })
    }

    async fn call(&mut self, id: u32, method: &str, params: Value) -> Result<Value, Status> {
        let message = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}).to_string();
        let input = self.stdin.as_mut().ok_or(Status::Unconfirmed)?;
        input
            .write_all(message.as_bytes())
            .await
            .map_err(|_| Status::Unconfirmed)?;
        input
            .write_all(b"\n")
            .await
            .map_err(|_| Status::Unconfirmed)?;
        loop {
            let mut line = Vec::new();
            let size = (&mut self.stdout)
                .take(MAX_FRAME)
                .read_until(b'\n', &mut line)
                .await
                .map_err(|_| Status::Unconfirmed)?;
            if size == 0 || !line.ends_with(b"\n") {
                return Err(Status::Unconfirmed);
            }
            let mut reply: Value =
                serde_json::from_slice(&line).map_err(|_| Status::Unconfirmed)?;
            if let Some(method) = reply["method"].as_str() {
                if method == "session/request_permission" || method == "elicitation/create" {
                    return Err(Status::ApprovalRequired);
                }
                if reply.get("id").is_some() {
                    return Err(Status::Unconfirmed);
                }
                continue;
            }
            if reply["id"].as_u64() == Some(u64::from(id)) {
                let error = &reply["error"];
                if (error["code"].as_i64() == Some(-32600)
                    && error["message"].as_str() == Some(BUSY))
                    || (error["code"].as_i64() == Some(-32603)
                        && error["data"]["details"]
                            .as_str()
                            .is_some_and(|details| details.starts_with(IN_USE)))
                {
                    return Err(Status::SessionHeld);
                }
                return reply
                    .get_mut("result")
                    .map(Value::take)
                    .ok_or(Status::Unconfirmed);
            }
        }
    }

    async fn prepare(&mut self, session: &str, workspace: &Path) -> Result<(), Status> {
        let result = self
            .call(
                1,
                "initialize",
                json!({
                    "protocolVersion":1, "clientCapabilities":{},
                    "clientInfo":{"name":"ReasonBraid","version":env!("CARGO_PKG_VERSION")}
                }),
            )
            .await?;
        if result["protocolVersion"] != 1
            || result["agentInfo"]["name"] != "Kimi Code CLI"
            || !result["agentInfo"]["version"]
                .as_str()
                .is_some_and(|version| version.starts_with("2.9.") || version.starts_with("2.10."))
        {
            return Err(Status::HarnessUnavailable);
        }
        self.call(
            2,
            "session/resume",
            json!({"sessionId":session,"cwd":workspace,"mcpServers":[]}),
        )
        .await
        .map(|_| ())
    }

    async fn prompt(&mut self, session: &str) -> Result<(), Status> {
        let reply = self.call(3, "session/prompt", json!({
            "sessionId":session,
            "prompt":[{"type":"text","text":"ReasonBraid mail is waiting. Check your enrolled inbox."}],
            "_meta":{"rejectIfBusy":true},
        })).await?;
        if reply["stopReason"] != "end_turn" {
            return Err(Status::Unconfirmed);
        }
        Ok(())
    }

    async fn close(&mut self, session: &str) -> Result<(), Status> {
        self.call(4, "session/close", json!({"sessionId":session}))
            .await?;
        drop(self.stdin.take());
        let exit = self.process.wait().await.map_err(|_| Status::Unconfirmed)?;
        if exit.success() {
            Ok(())
        } else {
            Err(Status::Unconfirmed)
        }
    }
}

#[derive(Default)]
pub(super) struct Supervisor {
    acp: Option<Acp>,
    managed: bool,
}

impl Supervisor {
    pub(super) fn managed() -> Self {
        Self {
            acp: None,
            managed: true,
        }
    }

    pub(super) async fn stop(&mut self) {
        if let Some(acp) = self.acp.as_mut() {
            drop(acp.stdin.take());
            if let Some(group) = acp.group {
                super::terminal_process::drain_owned_group(
                    &mut acp.process,
                    group,
                    Duration::from_secs(1),
                )
                .await;
            }
        }
        // A dropped dispatch or cleanup future leaves the process available
        // for the worker's outer shutdown path to verify and reap.
        self.acp = None;
    }

    pub(super) async fn dispatch(
        &mut self,
        cfg: &Config,
        api: &ApiClient,
        path: &Path,
        workspace: &Path,
        grant: &Grant,
        admitted: impl Fn() -> Result<bool, CliError>,
    ) -> Result<Status, DispatchError> {
        let result = dispatch_once(self, cfg, api, path, workspace, grant, admitted).await;
        self.stop().await;
        result
    }
}

/// Attempt one authorized wake for a saved Kimi Code CLI session.
pub async fn run(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let grant = Grant::read()?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    grant.validate_role(&role.id)?;
    if grant.remaining().is_zero() {
        return Ok(Status::InactiveGrant.json());
    }
    let path = listener_path(cfg, &api, &role);
    let stopped = || -> Result<bool, CliError> {
        Ok(MailboxRecord::read_current(&path.join("managed/control"))?.as_deref() == Some(b"stop"))
    };
    if stopped()? {
        return Ok(Status::InactiveGrant.json());
    }
    if !kimi_cli::is_paired_session(&path, &grant.session_id)? {
        return Err(CliError::usage(
            "The Kimi session must be paired with this saved role.".into(),
        ));
    }
    let workspace = current_workspace()?;
    let status = Supervisor::default()
        .dispatch(cfg, &api, &path, &workspace, &grant, || {
            Ok(!stopped()? && kimi_cli::is_paired_session(&path, &grant.session_id)?)
        })
        .await
        .map_err(DispatchError::into_source)?;
    Ok(status.json())
}

pub(super) fn current_workspace() -> Result<PathBuf, CliError> {
    std::env::current_dir().map_err(|error| {
        CliError::state(format!(
            "Could not locate the Kimi session work directory: {error}"
        ))
    })
}

async fn dispatch_once(
    owner: &mut Supervisor,
    cfg: &Config,
    api: &ApiClient,
    path: &Path,
    workspace: &Path,
    grant: &Grant,
    admitted: impl Fn() -> Result<bool, CliError>,
) -> Result<Status, DispatchError> {
    if grant.remaining().is_zero() || !admitted()? {
        return Ok(Status::InactiveGrant);
    }
    let record = MailboxRecord::open(&receipt_path(path, &grant.session_id))?;
    let mut receipts = Receipts::read(&record)?;
    if receipts.pending.is_some() {
        return Ok(Status::Unconfirmed);
    }
    let role_id = grant.role_id.to_string();
    let senders = grant.senders.iter().map(ToString::to_string).collect();
    let mut cursor = None;
    let mut seen = HashSet::new();
    let message = 'lookup: loop {
        let page = candidate_page(
            api,
            &role_id,
            &senders,
            &grant.kinds,
            grant.since,
            200,
            cursor.as_deref(),
        )
        .await
        .map_err(DispatchError::CandidateLookup)?;
        if grant.remaining().is_zero() {
            return Ok(Status::InactiveGrant);
        }
        for message in page.message_ids {
            if !settled_index(&record).contains_message(&message)? {
                break 'lookup message;
            }
        }
        let Some(next) = page.next else {
            return Ok(Status::WaitingForMail);
        };
        if !seen.insert(next.clone()) {
            return Err(CliError::Malformed("Repeated Kimi wake candidate cursor.".into()).into());
        }
        cursor = Some(next);
    };
    if grant.remaining().is_zero() || !admitted()? {
        return Ok(Status::InactiveGrant);
    }
    let home = grant.home()?;
    let acp = match Acp::launch(&home, workspace, cfg, &api.base, owner.managed) {
        Ok(acp) => owner.acp.insert(acp),
        Err(status) => return Ok(status),
    };
    match timeout(REQUEST_TIMEOUT, acp.prepare(&grant.session_id, workspace)).await {
        Ok(Ok(())) => (),
        Ok(Err(Status::SessionHeld)) => return Ok(Status::SessionHeld),
        _ => return Ok(Status::HarnessUnavailable),
    }
    if grant.remaining().is_zero() || !admitted()? {
        return Ok(Status::InactiveGrant);
    }
    receipts.pending = Some(message.clone());
    receipts.pending_id = Some(Uuid::now_v7().to_string());
    receipts.save(&record)?;
    let Ok(remaining) = grant.remaining_at(UtcTimestamp::now()) else {
        receipts.clear_pending();
        receipts.save(&record)?;
        return Ok(Status::InactiveGrant);
    };
    let status = match timeout(remaining, acp.prompt(&grant.session_id)).await {
        Ok(Ok(())) => match timeout(REQUEST_TIMEOUT, acp.close(&grant.session_id)).await {
            Ok(Ok(())) => {
                receipts.complete(&record)?;
                Status::Completed
            }
            _ => Status::Unconfirmed,
        },
        Ok(Err(Status::SessionHeld)) => {
            receipts.clear_pending();
            receipts.save(&record)?;
            Status::SessionHeld
        }
        Ok(Err(Status::ApprovalRequired)) => Status::ApprovalRequired,
        _ => Status::Unconfirmed,
    };
    Ok(status)
}

#[cfg(test)]
mod grant_tests {
    use super::*;

    #[test]
    fn kimi_grant_preserves_a_submillisecond_turn_budget() {
        let start = UtcTimestamp::from_unix_parts(1_785_000_000, 250_000).unwrap();
        let budget = Duration::from_micros(600);
        let grant = Grant {
            role_id: AgentRoleId::new(),
            session_id: "session_fixture".into(),
            kimi_home: "fixture".into(),
            senders: vec![AgentRoleId::new()],
            kinds: vec!["question".into()],
            since: start,
            expires_at: start.checked_add_duration(budget).unwrap(),
            paused: false,
        };
        assert_eq!(grant.remaining_at(start), Ok(budget));
        assert_eq!(
            grant.remaining_at(grant.expires_at),
            Err(WakeGrantHold::Expired)
        );
    }
}
