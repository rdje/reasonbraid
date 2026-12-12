//! Read metadata for one authorized role-to-Codex-session pairing.

use super::{mailbox_identity, resolve_mailbox_peer_name, role_mailbox};
use crate::{ApiClient, CliError, Config, PrincipalRef, StateFile};
use async_tungstenite::{
    tokio::{client_async_with_config, TokioAdapter},
    tungstenite::{protocol::WebSocketConfig, Message},
    WebSocketStream,
};
use futures_util::StreamExt;
use reasonbraid_core::{AgentRoleId, UtcTimestamp};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fmt,
    io::{self, IsTerminal, Read},
    path::PathBuf,
    time::Duration,
};
use tokio::net::UnixStream;
use uuid::Uuid;

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) mod policy_monitor;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) mod wake;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use policy_monitor::{
    run_session_policy_alerts, run_session_policy_monitor, PolicyAlertAction,
};

const MAX_PAIRING_BYTES: u64 = 16 * 1024;
const MAX_MESSAGE_BYTES: usize = 256 * 1024;
const REVIEW_TURN_LIMIT: usize = 20;
pub(super) const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pairing {
    pub(super) role_id: AgentRoleId,
    pub(super) thread_id: String,
    pub(super) workspace: PathBuf,
    pub(super) socket: PathBuf,
}

impl Pairing {
    pub(super) fn read() -> Result<Self, CliError> {
        let invalid = || {
            CliError::usage(
                "Supply the authorized Codex pairing as JSON on standard input: role_id, thread_id (UUID), workspace and socket (absolute paths).".into(),
            )
        };
        let pairing: Self = read_input(invalid)?;
        pairing.is_valid().then_some(pairing).ok_or_else(invalid)
    }

    pub(super) fn is_valid(&self) -> bool {
        Uuid::parse_str(&self.thread_id).is_ok_and(|id| id.to_string() == self.thread_id)
            && self.workspace.is_absolute()
            && self.socket.is_absolute()
    }
}

pub(super) async fn verify_pairing(
    api: &ApiClient,
    observer: &PrincipalRef,
    peer: &str,
    pairing: &Pairing,
) -> Result<(), CliError> {
    let verified = if pairing.role_id.to_string() == observer.id {
        let current = mailbox_identity(api, &observer.id).await?;
        current.principal_id == observer.id
            && Some(current.tenant_id.as_str()) == observer.tenant.as_deref()
            && current.name == peer
    } else {
        resolve_mailbox_peer_name(api, observer, peer).await? == pairing.role_id
    };
    if verified {
        Ok(())
    } else {
        Err(CliError::usage(
            "The resolved peer differs from the authorized pairing.".into(),
        ))
    }
}

pub(super) fn read_input<T: DeserializeOwned>(
    invalid: impl Fn() -> CliError,
) -> Result<T, CliError> {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    stdin
        .lock()
        .take(MAX_PAIRING_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    if bytes.len() as u64 > MAX_PAIRING_BYTES {
        return Err(invalid());
    }
    serde_json::from_slice(&bytes).map_err(|_| invalid())
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Unavailable {
    Connection,
    Timeout,
    Protocol,
    PairingMismatch,
    SavedOnly,
    SystemError,
    UnsupportedStatus,
}

impl Unavailable {
    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Connection => "daemon unavailable",
            Self::Timeout => "daemon query timed out",
            Self::Protocol => "metadata request failed",
            Self::PairingMismatch => "thread or workspace mismatch",
            Self::SavedOnly => "saved session only",
            Self::SystemError => "harness system error",
            Self::UnsupportedStatus => "unsupported harness status",
        }
    }
}

#[derive(Deserialize, Serialize)]
enum WaitFor {
    #[serde(rename(deserialize = "waitingOnApproval", serialize = "approval"))]
    Approval,
    #[serde(rename(deserialize = "waitingOnUserInput", serialize = "user_input"))]
    UserInput,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum CodexStatus {
    Idle,
    Active {
        #[serde(rename = "activeFlags")]
        flags: Vec<WaitFor>,
    },
    NotLoaded,
    SystemError,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum RuntimeState {
    Idle,
    Running,
    Waiting { waiting_for: Vec<WaitFor> },
    Unknown { reason: Unavailable },
}

impl fmt::Display for RuntimeState {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Idle => out.write_str("idle"),
            Self::Running => out.write_str("running"),
            Self::Waiting { waiting_for } => {
                let reasons = waiting_for
                    .iter()
                    .map(|reason| match reason {
                        WaitFor::Approval => "approval",
                        WaitFor::UserInput => "user input",
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(out, "waiting ({reasons})")
            }
            Self::Unknown { reason } => write!(out, "unknown ({})", reason.label()),
        }
    }
}

#[derive(Serialize)]
struct Observation<'a> {
    harness: &'static str,
    observed_at: &'a str,
    #[serde(flatten)]
    state: RuntimeState,
}

#[derive(Deserialize)]
struct ThreadMetadata {
    id: String,
    cwd: PathBuf,
    status: Value,
}

#[derive(Deserialize)]
struct ReadReply {
    thread: ThreadMetadata,
}

impl ThreadMetadata {
    fn check_pairing(&self, pairing: &Pairing) -> Result<(), Unavailable> {
        if self.id != pairing.thread_id || self.cwd != pairing.workspace {
            return Err(Unavailable::PairingMismatch);
        }
        Ok(())
    }

    fn state(self) -> Result<RuntimeState, Unavailable> {
        match self.status()? {
            CodexStatus::Idle => Ok(RuntimeState::Idle),
            CodexStatus::Active { flags } if flags.is_empty() => Ok(RuntimeState::Running),
            CodexStatus::Active { flags } => Ok(RuntimeState::Waiting { waiting_for: flags }),
            CodexStatus::NotLoaded => Err(Unavailable::SavedOnly),
            CodexStatus::SystemError => Err(Unavailable::SystemError),
        }
    }

    fn status(self) -> Result<CodexStatus, Unavailable> {
        serde_json::from_value(self.status).map_err(|_| Unavailable::UnsupportedStatus)
    }
}

type Socket = WebSocketStream<TokioAdapter<UnixStream>>;

async fn request<T: DeserializeOwned>(
    socket: &mut Socket,
    id: u32,
    method: &str,
    params: Value,
) -> Result<T, Unavailable> {
    socket
        .send(Message::text(
            json!({"id": id, "method": method, "params": params}).to_string(),
        ))
        .await
        .map_err(|_| Unavailable::Connection)?;
    while let Some(message) = socket.next().await {
        match message.map_err(|_| Unavailable::Connection)? {
            Message::Text(payload) => {
                let mut reply: Value =
                    serde_json::from_str(&payload).map_err(|_| Unavailable::Protocol)?;
                if reply.get("id").and_then(Value::as_u64) != Some(u64::from(id))
                    || reply.get("method").is_some()
                {
                    continue;
                }
                if reply.get("error").is_some() {
                    return Err(Unavailable::Protocol);
                }
                return serde_json::from_value(reply["result"].take())
                    .map_err(|_| Unavailable::Protocol);
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    Err(Unavailable::Connection)
}

async fn connect_codex(pairing: &Pairing) -> Result<Socket, Unavailable> {
    connect_codex_with(pairing, false).await
}

async fn connect_codex_with(pairing: &Pairing, experimental: bool) -> Result<Socket, Unavailable> {
    let stream = UnixStream::connect(&pairing.socket)
        .await
        .map_err(|_| Unavailable::Connection)?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES));
    let (mut socket, _) = client_async_with_config("ws://localhost/", stream, Some(config))
        .await
        .map_err(|_| Unavailable::Connection)?;
    let mut params = json!({
        "clientInfo": {"name": "reasonbraid_session_state", "version": env!("CARGO_PKG_VERSION")}
    });
    if experimental {
        params["capabilities"] = json!({"experimentalApi": true});
    }
    let initialized: Value = request(&mut socket, 1, "initialize", params).await?;
    if !initialized.is_object() {
        return Err(Unavailable::Protocol);
    }
    socket
        .send(Message::text(r#"{"method":"initialized"}"#))
        .await
        .map_err(|_| Unavailable::Connection)?;
    Ok(socket)
}

async fn read_thread(
    socket: &mut Socket,
    pairing: &Pairing,
    id: u32,
) -> Result<ThreadMetadata, Unavailable> {
    let reply: ReadReply = request(
        socket,
        id,
        "thread/read",
        json!({"threadId": pairing.thread_id, "includeTurns": false}),
    )
    .await?;
    reply.thread.check_pairing(pairing)?;
    Ok(reply.thread)
}

async fn read_codex(pairing: &Pairing) -> Result<RuntimeState, Unavailable> {
    let mut socket = connect_codex(pairing).await?;
    read_thread(&mut socket, pairing, 2).await?.state()
}

#[derive(Deserialize)]
struct TurnPage {
    data: Vec<TurnMetadata>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TurnMetadata {
    id: String,
    status: String,
    items: Vec<serde::de::IgnoredAny>,
    completed_at: Option<i64>,
    error: Option<TurnFailure>,
}

impl TurnMetadata {
    fn policy_stop(&self) -> Option<PolicyStopError> {
        if self.status != "failed" {
            return None;
        }
        let code = self.error.as_ref()?.codex_error_info.as_ref()?.as_str()?;
        match code {
            "cyberPolicy" => Some(PolicyStopError::CyberPolicy),
            "bioPolicy" => Some(PolicyStopError::BioPolicy),
            "misalignmentPolicyViolation" => Some(PolicyStopError::MisalignmentPolicyViolation),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TurnFailure {
    codex_error_info: Option<Value>,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) enum ReviewTurn {
    NotListed,
    InProgress,
    Ended,
    PolicyStop(PolicyStopError, Option<i64>),
}

async fn read_review_page(pairing: &Pairing) -> Result<TurnPage, CliError> {
    let read = async {
        let mut socket = connect_codex(pairing).await?;
        read_thread(&mut socket, pairing, 2).await?;
        request::<TurnPage>(
            &mut socket,
            3,
            "thread/turns/list",
            json!({"threadId": pairing.thread_id, "itemsView": "notLoaded", "limit": REVIEW_TURN_LIMIT}),
        )
        .await
    };
    let page = match tokio::time::timeout(PROBE_TIMEOUT, read).await {
        Ok(Ok(page)) => page,
        Ok(Err(reason)) => {
            return Err(CliError::usage(format!(
                "Could not read paired turn metadata ({})",
                reason.label()
            )))
        }
        Err(_) => {
            return Err(CliError::usage(
                "The paired turn metadata read timed out.".into(),
            ))
        }
    };
    if page.data.len() > REVIEW_TURN_LIMIT || page.data.iter().any(|entry| !entry.items.is_empty())
    {
        return Err(CliError::Malformed(
            "Expected bounded turn metadata without items.".into(),
        ));
    }
    Ok(page)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) async fn read_review_turn(
    pairing: &Pairing,
    turn_id: &str,
) -> Result<ReviewTurn, CliError> {
    let page = read_review_page(pairing).await?;
    let mut matching = page.data.iter().filter(|turn| turn.id == turn_id);
    let turn = matching.next();
    if matching.next().is_some() {
        return Err(CliError::Malformed(
            "Expected unique turn metadata without items.".into(),
        ));
    }
    let Some(turn) = turn else {
        return Ok(ReviewTurn::NotListed);
    };
    if let Some(error) = turn.policy_stop() {
        return Ok(ReviewTurn::PolicyStop(error, turn.completed_at));
    }
    match turn.status.as_str() {
        "completed" | "interrupted" | "failed" => Ok(ReviewTurn::Ended),
        "inProgress" => Ok(ReviewTurn::InProgress),
        _ => Err(CliError::Malformed("Unsupported Codex turn status.".into())),
    }
}

async fn policy_source(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    peer: &str,
    explicit_server: bool,
) -> Result<(ApiClient, PrincipalRef, Pairing), CliError> {
    if selected_role.is_some_and(|name| !state.principals.contains_key(name)) {
        return Err(CliError::usage(
            "Choose a saved observing role name with --as.".into(),
        ));
    }
    let pairing = Pairing::read()?;
    let (api, observer) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    verify_pairing(&api, &observer, peer, &pairing).await?;
    Ok((api, observer, pairing))
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum PolicyStopError {
    #[default]
    CyberPolicy,
    BioPolicy,
    MisalignmentPolicyViolation,
}

impl PolicyStopError {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub(super) fn is_legacy(error: &Self) -> bool {
        *error == Self::CyberPolicy
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PolicyStop {
    stop_id: String,
    error: PolicyStopError,
    completed_at_unix_s: Option<i64>,
}

pub(super) fn policy_stop_id(
    api: &ApiClient,
    role: AgentRoleId,
    thread: &str,
    turn: &str,
) -> String {
    let identity = json!([api.base, role, thread, turn]);
    format!("{:x}", Sha256::digest(identity.to_string()))
}

pub(super) async fn read_policy_stops(
    api: &ApiClient,
    pairing: &Pairing,
) -> Result<(usize, Vec<PolicyStop>), CliError> {
    let page = read_review_page(pairing).await?;
    let mut ids = BTreeSet::new();
    let mut stops = Vec::new();
    for turn in &page.data {
        if !ids.insert(&turn.id)
            || !Uuid::parse_str(&turn.id).is_ok_and(|id| id.to_string() == turn.id)
        {
            return Err(CliError::Malformed(
                "Expected unique Codex turn IDs in the policy observation.".into(),
            ));
        }
        if let Some(error) = turn.policy_stop() {
            stops.push(PolicyStop {
                stop_id: policy_stop_id(api, pairing.role_id, &pairing.thread_id, &turn.id),
                error,
                completed_at_unix_s: turn.completed_at,
            });
        }
    }
    Ok((page.data.len(), stops))
}

/// Read recent typed policy stops through an authorized Codex pairing.
pub async fn run_session_policy_stops(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    peer: &str,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, _, pairing) = policy_source(cfg, state, selected_role, peer, explicit_server).await?;
    let (scanned_turns, stops) = read_policy_stops(&api, &pairing).await?;
    crate::or_json(
        &json!({
            "harness": "codex",
            "observed_at": UtcTimestamp::now().to_rfc3339_millis_utc(),
            "scanned_turns": scanned_turns,
            "policy_stops": stops,
        }),
        json_out,
    )
}

async fn observe_codex(pairing: &Pairing) -> RuntimeState {
    match tokio::time::timeout(PROBE_TIMEOUT, read_codex(pairing)).await {
        Ok(Ok(state)) => state,
        Ok(Err(reason)) => RuntimeState::Unknown { reason },
        Err(_) => RuntimeState::Unknown {
            reason: Unavailable::Timeout,
        },
    }
}

pub(super) async fn require_idle(pairing: &Pairing) -> Result<(), CliError> {
    match observe_codex(pairing).await {
        RuntimeState::Idle => Ok(()),
        state => Err(CliError::usage(format!(
            "The check-in requires an idle paired Codex session. Observed {state}."
        ))),
    }
}

/// Verify an explicitly paired peer on its mailbox tenant, then read the local daemon.
pub async fn run_session_state(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    peer: &str,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let pairing = Pairing::read()?;
    let (api, observer) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    if resolve_mailbox_peer_name(&api, &observer, peer).await? != pairing.role_id {
        return Err(CliError::usage(
            "The resolved peer differs from the authorized pairing. Check the peer name and pairing.".into(),
        ));
    }
    let state = observe_codex(&pairing).await;
    let observed_at = UtcTimestamp::now().to_rfc3339_millis_utc();
    if json_out {
        return serde_json::to_string_pretty(&Observation {
            harness: "codex",
            observed_at: &observed_at,
            state,
        })
        .map_err(|_| CliError::Malformed("could not format the session observation".into()));
    }
    Ok(format!("codex {state} at {observed_at}\n"))
}
