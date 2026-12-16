//! # reasonbraid-cli
//!
//! The library behind the `rb` operator command: configuration, durable local
//! state and bootstrap recovery, the HTTP control client, and command functions
//! that return printable output. The binary supplies the argument parser.
//!
//! [`Config`] selects the server and state directory. The supported project
//! launcher sets CLI state under `.project-data/cli`; without an environment
//! override, the library uses `.reasonbraid-cli`. Storage operations resolve paths
//! against the current repository. [`DEFAULT_SERVER`] is the loopback development
//! address.
//!
//! The development profile presents [`PRINCIPAL_HEADER`] as its trusted principal
//! header. Locally stored names and explicit principal IDs feed that profile.
//! Deployment identity and authority requirements remain those of the server.
//!
//! Command and recovery contracts: `docs/book/src/cli.md`,
//! `docs/book/src/cli-state.md` and `docs/book/src/cli-bootstrap-state.md`.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reasonbraid_core::{
    AgentRoleId, AuthorityContext, ClientContext, CommandEnvelope, HumanPrincipalId, RequestId,
    TargetSelector, TenantId, ThreadId, PROTOCOL_VERSION,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

mod bootstrap_flow;
mod bootstrap_state;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod instance;
mod kill_point;
pub mod mailbox;
mod state_store;

pub use bootstrap_state::{
    BootstrapOutcome, BootstrapRecovery, BootstrapRequest, CompletedBootstrap,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use instance::{
    run_instance_list, run_instance_start, run_instance_start_with_ports, run_instance_status,
    run_instance_stop,
};

/// The control API's default dev-profile address (`rb-server`).
pub const DEFAULT_SERVER: &str = "http://127.0.0.1:4310";
/// The dev-profile principal header (mirrors the server's `PRINCIPAL_HEADER`).
pub const PRINCIPAL_HEADER: &str = "x-reasonbraid-principal";
pub(crate) const MAILBOX_CONNECTION_STATE_VERSION: u32 = 3;

// ── Configuration ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct Config {
    pub server_base: String,
    pub state_dir: PathBuf,
}

impl Config {
    /// Environment + defaults: `REASONBRAID_SERVER`, `REASONBRAID_CLI_STATE` (falls
    /// back to `<repo>/.reasonbraid-cli`). Storage resolves and validates paths
    /// against the current repository before reading or writing them.
    pub fn from_env() -> Self {
        let server_base = std::env::var("REASONBRAID_SERVER")
            .unwrap_or_else(|_| DEFAULT_SERVER.to_string())
            .trim_end_matches('/')
            .to_string();
        let state_dir = std::env::var_os("REASONBRAID_CLI_STATE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".reasonbraid-cli"));
        Self {
            server_base,
            state_dir,
        }
    }
}

// ── State file ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredPrincipal {
    pub kind: String,
    pub id: String,
    pub tenant: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredThread {
    pub tenant_id: String,
    pub subject: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateFile {
    pub version: u32,
    #[serde(deserialize_with = "state_store::unique_map")]
    pub principals: BTreeMap<String, StoredPrincipal>,
    #[serde(deserialize_with = "state_store::unique_map")]
    pub threads: BTreeMap<String, StoredThread>,
    /// Version-two durable request/recovery data; absent from legacy snapshots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bootstrap: Option<BootstrapRecovery>,
}

impl StateFile {
    /// Read one complete validated snapshot; a missing store creates no files.
    pub fn load(dir: &Path) -> Result<Self, CliError> {
        state_store::load(dir)
    }

    /// Atomically replace the complete snapshot under an exclusive process lock.
    /// This is not a merge operation: a separate load/modify/save sequence still
    /// needs a lock covering that whole sequence to avoid stale-snapshot updates.
    pub fn save(&self, dir: &Path) -> Result<(), CliError> {
        state_store::save(dir, self)
    }
}

/// A resolved actor for `--as`: the wire id, its kind, and the tenant this CLI knows
/// for it (from the state file — raw ids may have none).
pub struct PrincipalRef {
    pub id: String,
    pub kind: &'static str,
    pub tenant: Option<String>,
}

/// Resolve `--as` (a state-file name or a raw `hpr_…`/`rol_…` id).
pub fn resolve_principal(state: &StateFile, name_or_id: &str) -> Result<PrincipalRef, CliError> {
    if let Ok(h) = name_or_id.parse::<HumanPrincipalId>() {
        return Ok(PrincipalRef {
            tenant: state
                .principals
                .values()
                .find(|p| p.id == h.to_string())
                .map(|p| p.tenant.clone()),
            id: h.to_string(),
            kind: "human",
        });
    }
    if let Ok(r) = name_or_id.parse::<AgentRoleId>() {
        return Ok(PrincipalRef {
            tenant: state
                .principals
                .values()
                .find(|p| p.id == r.to_string())
                .map(|p| p.tenant.clone()),
            id: r.to_string(),
            kind: "role",
        });
    }
    match state.principals.get(name_or_id) {
        Some(p) => Ok(PrincipalRef {
            kind: if p.kind == "human" { "human" } else { "role" },
            id: p.id.clone(),
            tenant: Some(p.tenant.clone()),
        }),
        None => Err(CliError::usage(format!(
            "principal `{name_or_id}` is not enrolled in this CLI's state dir — run `rb enroll` first"
        ))),
    }
}

/// Resolve the tenant scope for a thread verb: explicit `--tenant`, then the stored
/// thread record, then the acting principal's stored tenant.
fn resolve_tenant(
    state: &StateFile,
    thread_id: &str,
    principal: &PrincipalRef,
    explicit: Option<&str>,
) -> Result<String, CliError> {
    if let Some(raw) = explicit {
        return raw
            .parse::<reasonbraid_core::TenantId>()
            .map(|t| t.to_string())
            .map_err(|_| CliError::usage(format!("tenant `{raw}` is malformed")));
    }
    if let Some(stored) = state.threads.get(thread_id) {
        return Ok(stored.tenant_id.clone());
    }
    if let Some(tenant) = &principal.tenant {
        return Ok(tenant.clone());
    }
    Err(CliError::usage(
        "cannot determine the tenant — pass --tenant or create the thread with this CLI"
            .to_string(),
    ))
}

// ── Errors ────────────────────────────────────────────────────────────────────────

#[derive(Debug)]
pub enum CliError {
    Http(reqwest::Error),
    Server {
        status: u16,
        code: String,
        message: String,
    },
    Malformed(String),
    State(String),
    Usage(String),
    SendUnconfirmed {
        cause: Box<CliError>,
        retry_id: Option<String>,
    },
    BroadcastUnconfirmed {
        cause: Box<CliError>,
        key: String,
    },
}

impl CliError {
    pub fn state(detail: String) -> Self {
        CliError::State(detail)
    }
    pub fn usage(detail: String) -> Self {
        CliError::Usage(detail)
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::Http(e) => write!(f, "transport error: {e}"),
            CliError::Server {
                status,
                code,
                message,
            } => write!(f, "server error ({status} {code}): {message}"),
            CliError::Malformed(detail) => write!(f, "malformed server response: {detail}"),
            CliError::State(detail) => write!(f, "state error: {detail}"),
            CliError::Usage(detail) => write!(f, "{detail}"),
            CliError::SendUnconfirmed {
                retry_id: Some(retry_id), ..
            } => write!(
                f,
                "Could not confirm the send.\nUse rb mailbox retry-send {retry_id} with the same CLI state, sending role, server and exact text."
            ),
            CliError::SendUnconfirmed { retry_id: None, .. } => write!(
                f,
                "Could not confirm the send.\nRepeat the exact request with your original recipient ID, request key, sending role, server, kind and text."
            ),
            CliError::BroadcastUnconfirmed { cause, key } => write!(
                f,
                "Could not confirm the broadcast. {cause}\nFor a safe retry, keep the same server, sending role and text. Use --idempotency-key {}.",
                key.escape_debug()
            ),
        }
    }
}

impl std::error::Error for CliError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CliError::Http(e) => Some(e),
            CliError::SendUnconfirmed { cause, .. }
            | CliError::BroadcastUnconfirmed { cause, .. } => Some(cause.as_ref()),
            _ => None,
        }
    }
}

impl From<reqwest::Error> for CliError {
    fn from(e: reqwest::Error) -> Self {
        CliError::Http(e)
    }
}

// ── HTTP client ───────────────────────────────────────────────────────────────────

pub struct ApiClient {
    base: String,
    http: reqwest::Client,
}

/// The dial ceiling. A refused connection fails on its own; this bounds the
/// case where the peer neither accepts nor refuses.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The WHOLE-request ceiling, covering the response body as well as the
/// exchange (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.3.2`).
///
/// Deliberately well above the server's own 15-second whole-operation budget,
/// so a legitimate request that waits behind a tenant guard is never cut by
/// this bound — the ceiling exists for a peer that never answers, not to
/// second-guess a server that is working.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

/// The reply ceiling, matched to the 8 MiB local-state limit. A reply larger
/// than the store could ever hold cannot become a published outcome, so reading
/// it to the end buys nothing and costs unbounded memory.
pub const MAX_REPLY_BYTES: usize = 8 * 1024 * 1024;

impl ApiClient {
    /// The only construction that does not check its base. Crate-private, and
    /// used exactly where the base has ALREADY been canonicalised — the
    /// bootstrap flow validates `request.server` before it gets here.
    pub(crate) fn new(base: impl Into<String>) -> Self {
        Self {
            base: base.into().trim_end_matches('/').to_string(),
            // A client that cannot be built is a programming error here: the
            // builder's only fallible inputs are TLS and resolver settings,
            // neither of which this configures.
            http: reqwest::Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .timeout(REQUEST_TIMEOUT)
                // The server base is CONFIGURED, by flag or environment. A
                // redirect would move a request that carries the dev principal
                // header — and, for a bootstrap, its request key — to a host the
                // operator did not name, and the default policy would follow up
                // to ten of them silently. A 3xx from the configured endpoint is
                // reported as the server response it is.
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    /// Build a client for a CONFIGURED endpoint, checking it first
    /// (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.3.3`).
    ///
    /// `--server` and `REASONBRAID_SERVER` were previously accepted verbatim by
    /// every verb except bootstrap. A base carrying userinfo is not a typo the
    /// transport ignores: it is sent as Basic credentials, which a control
    /// measured as `authorization: Basic …` on the wire. The same canonical
    /// check the bootstrap path has always applied now guards every verb, so a
    /// base with credentials, a query or a fragment is refused BEFORE a socket
    /// opens.
    pub fn for_base(base: &str) -> Result<Self, CliError> {
        Ok(Self::new(crate::bootstrap_state::canonical_server(base)?))
    }

    /// Preserve original bytes until the selected response codec validates them.
    ///
    /// The body is read in chunks against [`MAX_REPLY_BYTES`] rather than with
    /// `bytes()`, which would buffer whatever the peer sends. An oversized reply
    /// is a named refusal, not a truncation: a prefix of a JSON outcome is not
    /// an outcome, and accepting one would be worse than refusing it.
    async fn response_body(&self, mut response: reqwest::Response) -> Result<Vec<u8>, CliError> {
        let status = response.status().as_u16();
        let mut body: Vec<u8> = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if body.len() + chunk.len() > MAX_REPLY_BYTES {
                return Err(CliError::Malformed(format!(
                    "the server reply exceeds the {MAX_REPLY_BYTES}-byte limit"
                )));
            }
            body.extend_from_slice(&chunk);
        }
        let body = body;
        if !(200..300).contains(&status) {
            #[derive(Deserialize)]
            struct ErrorBody {
                code: String,
                message: String,
            }
            match serde_json::from_slice::<ErrorBody>(&body) {
                Ok(e) => {
                    return Err(CliError::Server {
                        status,
                        code: e.code,
                        message: e.message,
                    })
                }
                Err(_) => {
                    return Err(CliError::Server {
                        status,
                        code: "unknown".to_string(),
                        message: String::from_utf8_lossy(&body).into_owned(),
                    })
                }
            }
        }
        Ok(body.to_vec())
    }

    /// A 2xx JSON answer, or a typed server error (the `{code, message}` shape).
    async fn parse(&self, response: reqwest::Response) -> Result<Value, CliError> {
        let body = self.response_body(response).await?;
        serde_json::from_slice(&body).map_err(|e| CliError::Malformed(e.to_string()))
    }

    async fn enroll_bootstrap(
        &self,
        request: &BootstrapRequest,
    ) -> Result<BootstrapOutcome, CliError> {
        let mut body = json!({
            "kind": "human", "name": request.name,
            "bootstrap_request_id": request.request_id,
        });
        if let Some(actions) = &request.actions {
            body["actions"] = json!(actions);
        }
        let response = self
            .http
            .post(format!("{}/v1/enrollments", self.base))
            .json(&body)
            .send()
            .await?;
        let bytes = self.response_body(response).await?;
        bootstrap_flow::decode_outcome(&bytes, request)
    }

    pub async fn enroll(&self, body: Value) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}/v1/enrollments", self.base))
            .json(&body)
            .send()
            .await?;
        self.parse(response).await
    }

    /// The envelope with the optional delegation context (`.1.4.2`, ADR-009 —
    /// chain-in-envelope). The scope is computed by the CALLER (the command's
    /// own target — the honest minimal attenuation).
    fn envelope_with(
        operation: &str,
        body: Value,
        delegation: Option<(String, Option<String>, TargetSelector)>,
    ) -> CommandEnvelope {
        CommandEnvelope {
            protocol_version: PROTOCOL_VERSION.to_string(),
            operation: operation.to_string(),
            request_id: RequestId::new(),
            // A fresh opaque key per invocation (§9.2): every CLI call is a NEW
            // command; replays are only ever transport-level.
            idempotency_key: Uuid::now_v7().to_string(),
            expected_aggregate_version: None,
            body,
            authority_context: delegation.map(|(on_behalf_of, purpose, scope)| AuthorityContext {
                on_behalf_of,
                purpose,
                scope,
            }),
            client_context: ClientContext::default(),
            extensions: None,
        }
    }

    async fn post_command(
        &self,
        path: &str,
        principal: &str,
        envelope: &CommandEnvelope,
    ) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}{path}", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .json(envelope)
            .send()
            .await?;
        self.parse(response).await
    }

    pub async fn create_thread(
        &self,
        principal: &str,
        body: Value,
        delegation: Option<(String, Option<String>, TargetSelector)>,
    ) -> Result<Value, CliError> {
        let env = Self::envelope_with("thread.create", body, delegation);
        self.post_command("/v1/threads", principal, &env).await
    }

    /// Issue a one-time node enrollment token (`.1.2.1`; `tenant_admin` authority).
    pub async fn issue_node_token(&self, principal: &str, body: Value) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}/v1/nodes/enroll-tokens", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .json(&body)
            .send()
            .await?;
        self.parse(response).await
    }

    /// Quarantine one inbox command with a reason (`.1.2.3`).
    pub async fn revoke_node(&self, principal: &str, body: Value) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}/v1/nodes/revoke", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .json(&body)
            .send()
            .await?;
        self.parse(response).await
    }

    /// A tenant_admin POST to an arbitrary admin path (the `.1.3.2` revokes).
    pub async fn post_admin(
        &self,
        principal: &str,
        path: &str,
        body: Value,
    ) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}{}", self.base, path))
            .header(PRINCIPAL_HEADER, principal)
            .json(&body)
            .send()
            .await?;
        self.parse(response).await
    }

    /// A tenant_admin GET to an arbitrary admin path (the `.1.3.2` lists).
    pub async fn get_admin(
        &self,
        principal: &str,
        path: &str,
        tenant: &str,
    ) -> Result<Value, CliError> {
        let response = self
            .http
            .get(format!("{}{}?tenant_id={}", self.base, path, tenant))
            .header(PRINCIPAL_HEADER, principal)
            .send()
            .await?;
        self.parse(response).await
    }

    pub async fn quarantine_command(
        &self,
        principal: &str,
        body: Value,
    ) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}/v1/nodes/quarantine", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .json(&body)
            .send()
            .await?;
        self.parse(response).await
    }

    /// Replay one DEAD-LETTERED inbox command (`.2.4`): the quarantine clears,
    /// the admission decision refreshes, the row re-sequences to the tail.
    pub async fn replay_command(&self, principal: &str, body: Value) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}/v1/nodes/replay", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .json(&body)
            .send()
            .await?;
        self.parse(response).await
    }

    /// Arm the tenant's spend circuit breaker (`.3.2`): declare the threshold
    /// (BudgetDimensions JSON) — re-arming clears any trip.
    pub async fn arm_breaker(&self, principal: &str, body: Value) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}/v1/admin/breakers", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .json(&body)
            .send()
            .await?;
        self.parse(response).await
    }

    /// Reset the tenant's tripped spend circuit breaker (`.3.2`).
    pub async fn reset_breaker(&self, principal: &str, body: Value) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}/v1/admin/breakers/reset", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .json(&body)
            .send()
            .await?;
        self.parse(response).await
    }

    /// Inspect one node's inbox: delivery + quarantine facts per row (`.1.2.3`).
    pub async fn inspect_node_inbox(
        &self,
        principal: &str,
        tenant: &str,
        node_id: &str,
    ) -> Result<Value, CliError> {
        let response = self
            .http
            .get(format!("{}/v1/nodes/inbox", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .query(&[("tenant_id", tenant), ("node_id", node_id)])
            .send()
            .await?;
        self.parse(response).await
    }

    async fn read_node_presence(&self, principal: &str, node_id: &str) -> Result<Value, CliError> {
        let response = self
            .http
            .get(format!("{}/v1/nodes/presence", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .query(&[("node_id", node_id)])
            .send()
            .await?;
        self.parse(response).await
    }

    /// Prune DELIVERED inbox rows older than a retention window (`.1.2.3`) —
    /// an explicit, measured operator action.
    pub async fn prune_node_inbox(&self, principal: &str, body: Value) -> Result<Value, CliError> {
        let response = self
            .http
            .post(format!("{}/v1/nodes/inbox/prune", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .json(&body)
            .send()
            .await?;
        self.parse(response).await
    }

    pub async fn thread_command(
        &self,
        thread_id: &str,
        principal: &str,
        operation: &str,
        body: Value,
        delegation: Option<(String, Option<String>, TargetSelector)>,
    ) -> Result<Value, CliError> {
        let env = Self::envelope_with(operation, body, delegation);
        self.post_command(
            &format!("/v1/threads/{thread_id}/commands"),
            principal,
            &env,
        )
        .await
    }

    pub async fn get(&self, path: &str, principal: &str) -> Result<Value, CliError> {
        let response = self
            .http
            .get(format!("{}{path}", self.base))
            .header(PRINCIPAL_HEADER, principal)
            .send()
            .await?;
        self.parse(response).await
    }

    pub(crate) async fn mailbox_page(
        &self,
        path: &str,
        role: &str,
        limit: u16,
        after: Option<&str>,
    ) -> Result<Value, CliError> {
        let request = self
            .http
            .get(format!("{}{path}", self.base))
            .header(PRINCIPAL_HEADER, role)
            .query(&[("limit", limit)]);
        let request = match after {
            Some(cursor) => request.query(&[("after", cursor)]),
            None => request,
        };
        self.parse(request.send().await?).await
    }

    pub(crate) async fn mailbox_metadata(
        &self,
        role: &str,
        limit: u16,
        after: Option<&str>,
    ) -> Result<Value, CliError> {
        match self
            .mailbox_page("/v1/messages/metadata", role, limit, after)
            .await
        {
            // Older servers have no metadata route and do not record reads on GET.
            Err(CliError::Server {
                status: 404, code, ..
            }) if code == "unknown" => self.mailbox_page("/v1/messages", role, limit, after).await,
            result => result,
        }
    }
}

// ── Output ────────────────────────────────────────────────────────────────────────

fn or_json(value: &Value, json_out: bool) -> Result<String, CliError> {
    if json_out {
        serde_json::to_string_pretty(value).map_err(|e| CliError::Malformed(e.to_string()))
    } else {
        Ok(value.to_string())
    }
}

/// The human-readable summary of a command result.
fn command_summary(value: &Value) -> String {
    format!(
        "event {} ({}) — thread {} now {}",
        value["event_id"].as_str().unwrap_or("?"),
        value["event_type"].as_str().unwrap_or("?"),
        value["thread_id"].as_str().unwrap_or("?"),
        value["thread_state"].as_str().unwrap_or("?")
    )
}

// ── Verbs ─────────────────────────────────────────────────────────────────────────

pub async fn run_enroll(
    cfg: &Config,
    kind: &str,
    name: &str,
    tenant: Option<&str>,
    actions: Option<Vec<String>>,
    json_out: bool,
) -> Result<String, CliError> {
    run_enroll_with_recovery(cfg, kind, name, tenant, actions, json_out, false).await
}

/// Enroll normally, or explicitly recover the matching pending/latest completed
/// bootstrap. Recovery is valid only for a human without an existing tenant.
pub async fn run_enroll_with_recovery(
    cfg: &Config,
    kind: &str,
    name: &str,
    tenant: Option<&str>,
    actions: Option<Vec<String>>,
    json_out: bool,
    resume_bootstrap: bool,
) -> Result<String, CliError> {
    if kind == "human" && tenant.is_none() {
        return bootstrap_flow::run(cfg, name, actions, json_out, resume_bootstrap).await;
    }
    if resume_bootstrap {
        return Err(CliError::usage(
            "--resume-bootstrap requires human enrollment without --tenant".into(),
        ));
    }
    let mut writer = state_store::Writer::open(&cfg.state_dir)?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let mut body = json!({ "kind": kind, "name": name });
    if let Some(t) = tenant {
        body["tenant_id"] = json!(t);
    }
    if let Some(a) = actions {
        body["actions"] = json!(a);
    }
    let response = client.enroll(body).await?;
    let mut principal = enrollment_binding(&response, kind, name, tenant)?;

    // Record the principal (and the tenant it belongs to) locally.
    let state = writer.state_mut();
    if state.version == 0 {
        state.version = 1;
    }
    if let Some(previous) = state.principals.get(name) {
        if previous.id == principal.id
            && previous.tenant == principal.tenant
            && previous.server.as_deref() == Some(client.base.as_str())
        {
            principal.server.clone_from(&previous.server);
        }
    }
    state.principals.insert(name.to_string(), principal);
    writer.publish()?;

    if json_out {
        return or_json(&response, true);
    }
    let replayed = response["replayed"].as_bool().unwrap_or(false);
    Ok(format!(
        "{} {kind} `{name}` as {} in tenant {}{}",
        if replayed {
            "already enrolled"
        } else {
            "enrolled"
        },
        response["principal_id"].as_str().unwrap_or("?"),
        response["tenant_id"].as_str().unwrap_or("?"),
        response["boundary_id"]
            .as_str()
            .map(|b| format!("\nboundary: {b}"))
            .unwrap_or_default(),
    ))
}

fn canonical<T: std::str::FromStr + fmt::Display>(raw: &str) -> bool {
    raw.parse::<T>().is_ok_and(|id| id.to_string() == raw)
}

/// The ordinary enrollment reply, bound to its request before the store is
/// touched (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4.1`), as the keyed bootstrap binds
/// its own. A reply naming another tenant, name or kind, or no canonical
/// principal of the enrolled kind, does not answer this request: it is the
/// server's error, refused as malformed, and nothing is recorded. The store
/// would refuse a missing identity only at publication, as a LOCAL-state error
/// after the server had committed.
fn enrollment_binding(
    response: &Value,
    kind: &str,
    name: &str,
    tenant: Option<&str>,
) -> Result<StoredPrincipal, CliError> {
    let refuse = |what: &str| CliError::Malformed(format!("the enrollment reply {what}"));
    if response["kind"].as_str() != Some(kind) || response["name"].as_str() != Some(name) {
        return Err(refuse("names another kind or name than the one enrolled"));
    }
    let id = response["principal_id"]
        .as_str()
        .filter(|id| match kind {
            "human" => canonical::<HumanPrincipalId>(id),
            "role" => canonical::<AgentRoleId>(id),
            _ => false,
        })
        .ok_or_else(|| refuse("has no canonical principal of the enrolled kind"))?;
    let replied = response["tenant_id"]
        .as_str()
        .filter(|replied| canonical::<TenantId>(replied))
        .ok_or_else(|| refuse("has no canonical tenant"))?;
    // The caller's spelling is input; the server answers the canonical form.
    if let Some(asked) = tenant {
        if asked
            .parse::<TenantId>()
            .map(|asked| asked.to_string())
            .ok()
            != Some(replied.to_owned())
        {
            return Err(refuse("names another tenant than the one asked for"));
        }
    }
    Ok(StoredPrincipal {
        kind: kind.to_owned(),
        id: id.to_owned(),
        tenant: replied.to_owned(),
        server: None,
    })
}

#[derive(Debug, Clone, Default)]
pub struct BudgetArgs {
    pub calls: Option<u64>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub wall_clock_seconds: Option<u64>,
}

/// The typed create fields a CLI caller may name (`PHASE-1.1.3`); all `None`/`false`
/// lets the server apply its stated defaults (general / `quick_advice` / explicit invites).
#[derive(Debug, Clone, Default)]
pub struct CreateProfileArgs {
    pub classification: Option<String>,
    pub workflow_profile: Option<String>,
    pub allow_join_requests: bool,
    /// What the thread is expected to produce (`SIGNOFF-REPAIR.11.4.7.2.1.2.2`).
    pub expected_artifact: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub async fn run_thread_create(
    cfg: &Config,
    principal: &PrincipalRef,
    subject: &str,
    objective: &str,
    budget: &BudgetArgs,
    profile: &CreateProfileArgs,
    on_behalf_of: Option<&str>,
    purpose: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let writer = state_store::Writer::open(&cfg.state_dir)?;
    run_thread_create_in_store(
        cfg,
        writer,
        principal,
        subject,
        objective,
        budget,
        profile,
        on_behalf_of,
        purpose,
        json_out,
    )
    .await
}

/// Resolve a CLI name and optional tenant override from the fresh locked state.
/// The resolved-principal entrypoint remains available for explicit identities.
#[allow(clippy::too_many_arguments)]
pub async fn run_thread_create_named(
    cfg: &Config,
    name: &str,
    tenant: Option<&str>,
    subject: &str,
    objective: &str,
    budget: &BudgetArgs,
    profile: &CreateProfileArgs,
    on_behalf_of: Option<&str>,
    purpose: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let writer = state_store::Writer::open(&cfg.state_dir)?;
    let mut principal = resolve_principal(writer.state(), name)?;
    if let Some(tenant) = tenant {
        principal.tenant = Some(tenant.to_owned());
    }
    run_thread_create_in_store(
        cfg,
        writer,
        &principal,
        subject,
        objective,
        budget,
        profile,
        on_behalf_of,
        purpose,
        json_out,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn run_thread_create_in_store(
    cfg: &Config,
    mut writer: state_store::Writer,
    principal: &PrincipalRef,
    subject: &str,
    objective: &str,
    budget: &BudgetArgs,
    profile: &CreateProfileArgs,
    on_behalf_of: Option<&str>,
    purpose: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let tenant = principal.tenant.as_deref().ok_or_else(|| {
        CliError::usage("the acting principal has no tenant — pass --tenant".to_string())
    })?;
    let mut body = json!({ "tenant_id": tenant, "subject": subject, "objective": objective });
    if budget.calls.is_some()
        || budget.input_tokens.is_some()
        || budget.output_tokens.is_some()
        || budget.wall_clock_seconds.is_some()
    {
        body["budget"] = json!({
            "calls": budget.calls,
            "input_tokens": budget.input_tokens,
            "output_tokens": budget.output_tokens,
            "wall_clock_seconds": budget.wall_clock_seconds,
        });
    }
    // The typed create fields (`PHASE-1.1.3`): sent only when named; the server
    // applies the stated defaults (general / `quick_advice` / explicit-invites).
    // The CLI takes the human kebab-case profile spelling and normalizes it to
    // the wire's snake_case (the server's typed error names the wire values).
    if let Some(c) = &profile.classification {
        body["classification"] = json!(c);
    }
    if let Some(w) = &profile.workflow_profile {
        body["workflow_profile"] = json!(w.replace('-', "_"));
    }
    if profile.allow_join_requests {
        body["participant_rules"] = json!({ "allow_join_requests": true });
    }
    if let Some(artifact) = &profile.expected_artifact {
        body["expected_artifact"] = json!(artifact);
    }
    let delegation = on_behalf_of.map(|subject| {
        (
            subject.to_string(),
            purpose.map(|p| p.to_string()),
            TargetSelector::TenantWide,
        )
    });
    let response = client
        .create_thread(&principal.id, body, delegation)
        .await?;
    // Checked before the store is touched (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4.1`):
    // a reply with no canonical thread id is the server's error, not local state's.
    let thread_id = response["thread_id"]
        .as_str()
        .filter(|id| canonical::<ThreadId>(id))
        .ok_or_else(|| {
            CliError::Malformed("the thread-create reply has no canonical thread_id".into())
        })?;

    // Remember the thread → tenant mapping for later verbs.
    let state = writer.state_mut();
    if state.version == 0 {
        state.version = 1;
    }
    state.threads.insert(
        thread_id.to_string(),
        StoredThread {
            tenant_id: tenant.to_string(),
            subject: subject.to_string(),
        },
    );
    writer.publish()?;

    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "created thread {thread_id} (state: open)\n{}",
        command_summary(&response)
    ))
}

/// Shared arguments for commands on an existing thread.
pub struct ThreadVerbArgs {
    pub thread_id: String,
    pub tenant: Option<String>,
    pub operation: &'static str,
    pub body: Value,
    /// The delegated subject (`--on-behalf-of <hpr_…|rol_…>`, `.1.4.2`).
    pub on_behalf_of: Option<String>,
    pub purpose: Option<String>,
    pub json_out: bool,
}

pub async fn run_thread_verb(
    cfg: &Config,
    state: &StateFile,
    principal: &PrincipalRef,
    args: &ThreadVerbArgs,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let tenant = resolve_tenant(state, &args.thread_id, principal, args.tenant.as_deref())?;
    let mut full = args.body.clone();
    let obj = full.as_object_mut().expect("verb body is an object");
    obj.insert("tenant_id".to_string(), json!(tenant));
    // Match the authorization target: removal requires tenant administration;
    // other existing-thread verbs retain single-thread attenuation.
    let delegation = args.on_behalf_of.as_ref().map(|subject| {
        (
            subject.clone(),
            args.purpose.clone(),
            match args.operation {
                "thread.remove_participant" => TargetSelector::TenantWide,
                _ => TargetSelector::Threads {
                    threads: vec![args.thread_id.parse().expect("the thread id parses")],
                },
            },
        )
    });
    let response = client
        .thread_command(
            &args.thread_id,
            &principal.id,
            args.operation,
            full,
            delegation,
        )
        .await?;
    if args.json_out {
        return or_json(&response, true);
    }
    Ok(command_summary(&response))
}

pub async fn run_inspect_thread(
    cfg: &Config,
    state: &StateFile,
    principal: &PrincipalRef,
    thread_id: &str,
    tenant_explicit: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let tenant = resolve_tenant(state, thread_id, principal, tenant_explicit)?;
    let tenant_q = format!("tenant_id={tenant}");
    let thread = client
        .get(
            &format!("/v1/threads/{thread_id}?{tenant_q}"),
            &principal.id,
        )
        .await?;
    let events = client
        .get(
            &format!("/v1/threads/{thread_id}/events?{tenant_q}"),
            &principal.id,
        )
        .await?;
    let audit = client
        .get(
            &format!("/v1/threads/{thread_id}/audit?{tenant_q}"),
            &principal.id,
        )
        .await?;
    if json_out {
        return or_json(
            &json!({ "thread": thread, "events": events, "audit": audit }),
            true,
        );
    }

    let st = &thread["state"];
    let mut out = String::new();
    out.push_str(&format!(
        "thread: {} (tenant {})\nsubject: {}\nobjective: {}\nstate: {}{}\n",
        thread_id,
        tenant,
        st["subject"].as_str().unwrap_or("?"),
        st["objective"].as_str().unwrap_or("?"),
        st["state"].as_str().unwrap_or("?"),
        st["close_reason"]
            .as_str()
            .map(|r| format!(" — reason: {r}"))
            .or_else(|| {
                st["cancel_reason"]
                    .as_str()
                    .map(|r| format!(" — cancelled: {r}"))
            })
            .unwrap_or_default(),
    ));
    // §26 step 7's audit view: what the thread was asked to produce, beside the
    // stop reason on the line above (`SIGNOFF-REPAIR.11.4.7.2.1.2.2`).
    if let Some(artifact) = st["expected_artifact"].as_str() {
        out.push_str(&format!("expected artifact: {artifact}\n"));
    }
    out.push_str(&format!(
        "classification: {} · workflow: {}\n",
        st["classification"].as_str().unwrap_or("?"),
        st["workflow_profile"].as_str().unwrap_or("?"),
    ));
    out.push_str("participants:\n");
    if let Some(participants) = st["participants"].as_object() {
        for (id, state) in participants {
            out.push_str(&format!("  {id}: {}\n", state.as_str().unwrap_or("?")));
        }
    }
    out.push_str(&format!(
        "counters: contributions={} revisions={} open_challenges={}\n",
        st["contributions"].as_u64().unwrap_or(0),
        st["revisions"].as_u64().unwrap_or(0),
        st["open_challenges"].as_u64().unwrap_or(0),
    ));
    out.push_str(&format!(
        "ceiling: {}\n",
        st["ceiling_id"].as_str().unwrap_or("?")
    ));
    out.push_str("events:\n");
    for event in events["events"].as_array().cloned().unwrap_or_default() {
        out.push_str(&format!(
            "  {} #{} {} {}\n",
            event["event_id"].as_str().unwrap_or("?"),
            event["aggregate_version"].as_i64().unwrap_or(0),
            event["event_type"].as_str().unwrap_or("?"),
            event["body"]["content"]
                .as_str()
                .or(event["body"]["reason"].as_str())
                .or(event["body"]["subject"].as_str())
                .unwrap_or("")
        ));
    }
    out.push_str("audit:\n");
    for record in audit["records"].as_array().cloned().unwrap_or_default() {
        out.push_str(&format!(
            "  {} {} {} as {} — digest {}\n",
            record["record_id"].as_str().unwrap_or("?"),
            record["decision"].as_str().unwrap_or("?"),
            record["action"].as_str().unwrap_or("?"),
            record["actor"].as_str().unwrap_or("?"),
            record["policy_digest"].as_str().unwrap_or("?")
        ));
    }
    Ok(out)
}

/// `rb inspect budget` — the `.1.6.1` budget read surface: the ceiling + every
/// reservation row (held vs settled usage, denials with reasons) from the ledger,
/// read-only and inspect-gated by the server. `--json` passes the raw view through.
pub async fn run_inspect_budget(
    cfg: &Config,
    state: &StateFile,
    principal: &PrincipalRef,
    thread_id: &str,
    tenant_explicit: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let tenant = resolve_tenant(state, thread_id, principal, tenant_explicit)?;
    let budget = client
        .get(
            &format!("/v1/threads/{thread_id}/budget?tenant_id={tenant}"),
            &principal.id,
        )
        .await?;
    if json_out {
        return or_json(&budget, true);
    }

    let ceiling = &budget["ceiling"];
    let mut out = String::new();
    out.push_str(&format!(
        "budget for thread {thread_id} (tenant {tenant})\nceiling: {} (policy {}) — created {}\n",
        ceiling["ceiling_id"].as_str().unwrap_or("?"),
        ceiling["policy_version"].as_str().unwrap_or("?"),
        ceiling["created_at"].as_str().unwrap_or("?"),
    ));
    out.push_str(&format!("dimensions: {}\n", ceiling["dimensions"]));
    let reservations = budget["reservations"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    out.push_str(&format!("reservations ({}):\n", reservations.len()));
    for r in reservations {
        let usage = r
            .get("usage")
            .map(|u| u.to_string())
            .unwrap_or_else(|| "—".to_string());
        out.push_str(&format!(
            "  {} {} held={} usage={}{}{}\n",
            r["reservation_id"].as_str().unwrap_or("?"),
            r["status"].as_str().unwrap_or("?"),
            r["dimensions"],
            usage,
            r["reason"]
                .as_str()
                .map(|s| format!(" — reason: {s}"))
                .unwrap_or_default(),
            r["settled_at"]
                .as_str()
                .map(|t| format!(" (settled {t})"))
                .unwrap_or_default(),
        ));
    }
    Ok(out)
}

pub async fn run_inspect_threads(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant_explicit: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let tenant = tenant_explicit
        .or(principal.tenant.as_deref())
        .ok_or_else(|| {
            CliError::usage("cannot determine the tenant — pass --tenant".to_string())
        })?;
    let listed = client
        .get(&format!("/v1/threads?tenant_id={tenant}"), &principal.id)
        .await?;
    if json_out {
        return or_json(&listed, true);
    }
    let mut out = format!("threads in tenant {tenant}:\n");
    for thread in listed["threads"].as_array().cloned().unwrap_or_default() {
        out.push_str(&format!(
            "  {} [{}] {}\n",
            thread["thread_id"].as_str().unwrap_or("?"),
            thread["state"].as_str().unwrap_or("?"),
            thread["subject"].as_str().unwrap_or("?")
        ));
    }
    Ok(out)
}

/// Resolve `--agent` for invite: a state-file name or a raw `rol_…` id.
pub fn resolve_agent(state: &StateFile, name_or_id: &str) -> Result<String, CliError> {
    if let Ok(role) = name_or_id.parse::<AgentRoleId>() {
        return Ok(role.to_string());
    }
    match state.principals.get(name_or_id) {
        Some(p) if p.kind == "role" => Ok(p.id.clone()),
        Some(_) => Err(CliError::usage(format!(
            "principal `{name_or_id}` is a human, not an agent role"
        ))),
        None => Err(CliError::usage(format!(
            "agent role `{name_or_id}` is not enrolled in this CLI's state dir"
        ))),
    }
}

/// Issue a one-time node enrollment token (`.1.2.1`): the operator prints the
/// token + nonce, the node consumes them at `rb-node --enroll-token …`.
pub async fn run_issue_node_token(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    node_id: &str,
    host_claim: &str,
    ttl_seconds: Option<i64>,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let mut body = json!({
        "tenant_id": tenant,
        "node_id": node_id,
        "host_claim": host_claim,
    });
    if let Some(ttl) = ttl_seconds {
        body["ttl_seconds"] = json!(ttl);
    }
    let response = client.issue_node_token(&principal.id, body).await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "issued node enrollment token {} (nonce {}, expires {})\n\
         the node consumes it with: rb-node --enroll-token {} --enroll-nonce <nonce> --host-claim {}",
        response["token_id"].as_str().unwrap_or("?"),
        response["nonce"].as_str().unwrap_or("?"),
        response["expires_at"].as_str().unwrap_or("?"),
        response["token_id"].as_str().unwrap_or("?"),
        host_claim,
    ))
}

/// Quarantine one inbox command (`.1.2.3`): the replay/poll paths skip it from
/// then on — the reason is stored WITH the row, so the skip is explainable.
pub async fn run_revoke_node(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    node_id: &str,
    reason: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .revoke_node(
            &principal.id,
            json!({
                "tenant_id": tenant,
                "node_id": node_id,
                "reason": reason,
            }),
        )
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "node {} revoked ({} certificate(s), at {})\n",
        response["node_id"].as_str().unwrap_or("?"),
        response["revoked_certificates"].as_i64().unwrap_or(0),
        response["revoked_at"].as_str().unwrap_or("?"),
    ))
}

pub async fn run_quarantine_command(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    node_id: &str,
    command_id: &str,
    reason: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .quarantine_command(
            &principal.id,
            json!({
                "tenant_id": tenant,
                "node_id": node_id,
                "command_id": command_id,
                "reason": reason,
            }),
        )
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "quarantined command {} in node {}'s inbox ({})",
        response["command_id"].as_str().unwrap_or("?"),
        response["node_id"].as_str().unwrap_or("?"),
        response["quarantined_at"].as_str().unwrap_or("?"),
    ))
}

/// The reason a possible-duplicate replay carries, when one was asked for
/// (`SIGNOFF-REPAIR.4.4.7.2.3`). The authorization and its reason come
/// together or not at all: the authorization without a reason is refused
/// here rather than by the server, and a reason without the authorization
/// would be silently ignored, so it is refused too.
pub fn possible_duplicate_reason(
    allow_possible_duplicate: bool,
    reason: Option<String>,
) -> Result<Option<String>, CliError> {
    match (allow_possible_duplicate, reason) {
        (true, Some(reason)) if !reason.trim().is_empty() => Ok(Some(reason)),
        (true, _) => Err(CliError::usage(
            "--allow-possible-duplicate needs --reason: why the duplicate risk is accepted"
                .to_string(),
        )),
        (false, Some(_)) => Err(CliError::usage(
            "--reason only applies with --allow-possible-duplicate".to_string(),
        )),
        (false, None) => Ok(None),
    }
}

/// The replay's request body: the plain replay, or, with a reason, the
/// possible-duplicate one.
pub fn replay_request_body(
    tenant: &str,
    node_id: &str,
    command_id: &str,
    possible_duplicate_reason: Option<&str>,
) -> Value {
    let mut body = json!({
        "tenant_id": tenant,
        "node_id": node_id,
        "command_id": command_id,
    });
    if let Some(reason) = possible_duplicate_reason {
        body["allow_possible_duplicate"] = json!(true);
        body["reason"] = json!(reason);
    }
    body
}

/// Replay one dead-lettered inbox command (`.2.4`; tenant_admin): the
/// quarantine clears and the command re-enters the delivery tail with a
/// fresh admission decision. With `possible_duplicate_reason`, the replay also
/// authorizes the possible duplicate of an `outcome_unknown` the node refused to
/// retry, and runs under a fresh reservation (`SIGNOFF-REPAIR.4.4.7.2`).
pub async fn run_replay_command(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    node_id: &str,
    command_id: &str,
    possible_duplicate_reason: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .replay_command(
            &principal.id,
            replay_request_body(tenant, node_id, command_id, possible_duplicate_reason),
        )
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    let authorization = match response["reservation_id"].as_str() {
        Some(reservation) => {
            format!(", authorizing a possible duplicate under reservation {reservation}")
        }
        None => String::new(),
    };
    Ok(format!(
        "replayed command {} in node {}'s inbox ({}){authorization}",
        response["command_id"].as_str().unwrap_or("?"),
        response["node_id"].as_str().unwrap_or("?"),
        response["replayed_at"].as_str().unwrap_or("?"),
    ))
}

#[derive(Serialize)]
pub struct NodeAdjudicationInput<'a> {
    pub tenant_id: &'a str,
    pub node_id: &'a str,
    pub attempt_id: &'a str,
    pub verdict: &'a str,
    pub reason: &'a str,
}

#[derive(Deserialize)]
struct NodeAdjudicationReceipt {
    node_id: String,
    attempt_id: String,
    verdict: String,
    adjudicated_at: String,
    applied_by_node: bool,
}

/// Submit a verdict through the audited tenant-admin route.
pub async fn run_adjudicate_attempt(
    cfg: &Config,
    principal: &PrincipalRef,
    input: NodeAdjudicationInput<'_>,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .post_admin(
            &principal.id,
            "/v1/admin/nodes/ambiguous-attempts/adjudicate",
            json!(&input),
        )
        .await?;
    let receipt = NodeAdjudicationReceipt::deserialize(&response)
        .map_err(|error| CliError::Malformed(format!("adjudication receipt: {error}")))?;
    if receipt.node_id != input.node_id
        || receipt.attempt_id != input.attempt_id
        || receipt.verdict != input.verdict
    {
        return Err(CliError::Malformed(
            "adjudication receipt does not match the submitted node, attempt and verdict".into(),
        ));
    }
    if json_out {
        return or_json(&response, true);
    }
    let reconciliation = if receipt.applied_by_node {
        "The node has applied the verdict."
    } else {
        "Awaiting node reconciliation."
    };
    Ok(format!(
        "recorded {} for attempt {} on node {} at {}. {reconciliation}",
        receipt.verdict, receipt.attempt_id, receipt.node_id, receipt.adjudicated_at
    ))
}

/// Inspect one node's inbox (`.1.2.3`): delivery + quarantine facts per row.
pub async fn run_inspect_node_inbox(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    node_id: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .inspect_node_inbox(&principal.id, tenant, node_id)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format_node_inbox(node_id, &response))
}

fn format_node_inbox(node_id: &str, response: &Value) -> String {
    let rows = response["rows"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut out = format!(
        "node {}'s inbox ({} row{}):\n",
        node_id,
        rows.len(),
        if rows.len() == 1 { "" } else { "s" },
    );
    for row in rows {
        let cursor = row["cursor"].as_i64().unwrap_or(0);
        let command = row["command_id"].as_str().unwrap_or("?");
        let acknowledged = !row["acknowledged_at"].is_null();
        let delivery = match row["delivery_state"].as_str() {
            Some(state) => {
                let receipt = if acknowledged {
                    "transport acknowledged"
                } else {
                    "no transport acknowledgement"
                };
                format!("{state} ({receipt})")
            }
            None if acknowledged => "delivered".into(),
            None => "undelivered".into(),
        };
        out.push_str(&format!("  #{cursor} {command} — {delivery}"));
        if let Some(reason) = row["quarantine_reason"].as_str() {
            out.push_str(&format!(" — QUARANTINED ({reason})"));
        }
        out.push('\n');
        let refusal = &row["result_refusal"];
        if let (Some(code), Some(message)) = (refusal["code"].as_str(), refusal["message"].as_str())
        {
            out.push_str(&format!("    Result refused ({code}): {message}\n"));
        }
    }
    out
}

#[derive(Deserialize)]
struct NodePresenceListing {
    tenant_id: String,
    nodes: Vec<NodePresenceRow>,
}

#[derive(Deserialize)]
struct NodePresenceRow {
    node_id: String,
    state: String,
    last_seen_at: Option<String>,
    lease_expires_at: Option<String>,
    hold: Option<String>,
    backlog: Option<NodePresenceBacklog>,
    region: Option<String>,
    route: Option<String>,
    route_refusal: Option<String>,
}

#[derive(Deserialize)]
struct NodePresenceBacklog {
    undelivered: u64,
    cap: u64,
}

/// List tenant-bound enrolled nodes, including known offline nodes.
pub async fn run_inspect_node_presence(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/nodes/presence", tenant)
        .await?;
    let listing = NodePresenceListing::deserialize(&response)
        .map_err(|error| CliError::Malformed(format!("node presence listing: {error}")))?;
    if listing.tenant_id != tenant {
        return Err(CliError::Malformed(
            "node presence listing does not match the requested tenant".into(),
        ));
    }
    if json_out {
        return or_json(&response, true);
    }

    let mut out = format!(
        "tenant {tenant}'s enrolled nodes ({}):\n",
        listing.nodes.len()
    );
    for row in &listing.nodes {
        write_node_presence_row(&mut out, row, "  ");
    }
    Ok(out)
}

/// Read a known node in the acting principal's tenant.
pub async fn run_inspect_one_node_presence(
    cfg: &Config,
    principal: &PrincipalRef,
    node_id: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client.read_node_presence(&principal.id, node_id).await?;
    let row = NodePresenceRow::deserialize(&response)
        .map_err(|error| CliError::Malformed(format!("node presence: {error}")))?;
    if row.node_id != node_id {
        return Err(CliError::Malformed(
            "node presence does not match the requested node".into(),
        ));
    }
    if json_out {
        return or_json(&response, true);
    }
    let mut out = String::new();
    write_node_presence_row(&mut out, &row, "");
    Ok(out)
}

fn write_node_presence_row(out: &mut String, row: &NodePresenceRow, indent: &str) {
    out.push_str(&format!(
        "{indent}{} — {} — last seen {} — lease expires {}\n",
        row.node_id,
        row.state,
        row.last_seen_at.as_deref().unwrap_or("unrecorded"),
        row.lease_expires_at.as_deref().unwrap_or("unrecorded"),
    ));
    if let Some(hold) = &row.hold {
        out.push_str(&format!("{indent}  hold: {hold}\n"));
    }
    if let Some(backlog) = &row.backlog {
        out.push_str(&format!(
            "{indent}  undelivered backlog: {}/{}\n",
            backlog.undelivered, backlog.cap,
        ));
    }
    if let Some(route) = &row.route {
        let region = row.region.as_deref().unwrap_or("unassigned");
        out.push_str(&format!("{indent}  route: {route} (region {region})\n"));
    }
    if let Some(refusal) = &row.route_refusal {
        out.push_str(&format!("{indent}  route refusal: {refusal}\n"));
    }
}

/// Prune finished inbox rows older than `min_age_seconds` (`.1.2.3`): an
/// explicit, measured operator action — the response carries the deleted count
/// and the before/after census.
///
/// ⚠️ THREE classes are removed: rows the node acknowledged holding, rows that
/// were NEVER delivered because the grant that admitted them passed its own
/// expiry (§10.6's `expired`, `.11.24.1.1.2.1.1`), and rows never delivered
/// because that grant was REVOKED (§10.6's `revoked`, `.11.24.1.1.2.1.1.1`).
/// This summary names all three, because *pruned N delivered rows* was a true
/// sentence
/// only while the second class could not be reached — and saying "delivered"
/// about work that was never handed over is the mistake the receipt's own
/// breakdown exists to prevent.
pub async fn run_prune_node_inbox(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    node_id: &str,
    min_age_seconds: i64,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .prune_node_inbox(
            &principal.id,
            json!({
                "tenant_id": tenant,
                "node_id": node_id,
                "min_age_seconds": min_age_seconds,
            }),
        )
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "pruned {} row(s) from node {}'s inbox — {} delivered, {} expired undelivered, \
         {} revoked undelivered (before {}, after {}, cutoff {})",
        response["deleted"].as_i64().unwrap_or(0),
        node_id,
        response["deleted_delivered"].as_i64().unwrap_or(0),
        response["deleted_expired"].as_i64().unwrap_or(0),
        response["deleted_revoked"].as_i64().unwrap_or(0),
        response["before"].as_i64().unwrap_or(0),
        response["after"].as_i64().unwrap_or(0),
        response["cutoff_at"].as_str().unwrap_or("?"),
    ))
}

// ── Grant/boundary revocation + inspection (`.1.3.2`) ─────────────────────────

/// Revoke a grant (tenant_admin-audited server-side; the subject loses its
/// authority at the next decision).
pub async fn run_grant_revoke(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    grant_id: &str,
    reason: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .post_admin(
            &principal.id,
            &format!("/v1/admin/grants/{grant_id}/revoke"),
            json!({ "tenant_id": tenant, "reason": reason }),
        )
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "grant {grant_id} revoked (at {})\n",
        response["revoked_at"].as_str().unwrap_or("?")
    ))
}

/// Revoke the enrollment boundary — the tenant's ceiling is gone, so every
/// grant under it is refused at the next decision.
pub async fn run_boundary_revoke(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    boundary_id: &str,
    reason: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .post_admin(
            &principal.id,
            &format!("/v1/admin/boundaries/{boundary_id}/revoke"),
            json!({ "tenant_id": tenant, "reason": reason }),
        )
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "boundary {boundary_id} revoked (at {})\n",
        response["revoked_at"].as_str().unwrap_or("?")
    ))
}

/// The tenant's grants with their statuses (tenant_admin).
pub async fn run_inspect_grants(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/grants", tenant)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    let grants = response["grants"].as_array().cloned().unwrap_or_default();
    let mut out = format!("tenant {tenant}'s grants ({}):\n", grants.len());
    for g in grants {
        out.push_str(&format!(
            "  {} — {} {} — {}\n",
            g["grant_id"].as_str().unwrap_or("?"),
            g["subject_kind"].as_str().unwrap_or("?"),
            g["subject_id"].as_str().unwrap_or("?"),
            g["status"].as_str().unwrap_or("?"),
        ));
    }
    Ok(out)
}

/// The tenant's enrollment boundaries with their statuses (tenant_admin).
pub async fn run_inspect_boundaries(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/boundaries", tenant)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    let boundaries = response["boundaries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut out = format!("tenant {tenant}'s boundaries ({}):\n", boundaries.len());
    for b in boundaries {
        out.push_str(&format!(
            "  {} — {} — {}\n",
            b["boundary_id"].as_str().unwrap_or("?"),
            b["status"].as_str().unwrap_or("?"),
            b["target_owner"].as_str().unwrap_or("?"),
        ));
    }
    Ok(out)
}

/// The tenant's incarnations with their §8.1 facts (`.1.6.1`; tenant_admin).
pub async fn run_inspect_incarnations(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/incarnations", tenant)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    let incarnations = response["incarnations"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut out = format!("tenant {tenant}'s incarnations ({}):\n", incarnations.len());
    for i in incarnations {
        out.push_str(&format!(
            "  {} — {} — {}/{}/{} — since {}\n",
            i["incarnation_id"].as_str().unwrap_or("?"),
            i["role_id"].as_str().unwrap_or("?"),
            i["provider"].as_str().unwrap_or("?"),
            i["model"].as_str().unwrap_or("?"),
            i["harness"].as_str().unwrap_or("?"),
            i["valid_from"].as_str().unwrap_or("?"),
        ));
    }
    Ok(out)
}

/// Arm the tenant's spend circuit breaker (`.3.2`; tenant_admin).
pub async fn run_breaker_arm(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    threshold: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let threshold: serde_json::Value = serde_json::from_str(threshold)
        .map_err(|e| CliError::usage(format!("--threshold is not JSON: {e}")))?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .arm_breaker(
            &principal.id,
            json!({ "tenant_id": tenant, "threshold": threshold }),
        )
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "armed tenant {tenant}'s spend breaker ({})",
        response["armed"].as_bool().unwrap_or(false)
    ))
}

/// Reset the tenant's tripped spend circuit breaker (`.3.2`; tenant_admin).
pub async fn run_breaker_reset(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .reset_breaker(&principal.id, json!({ "tenant_id": tenant }))
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "reset tenant {tenant}'s spend breaker ({})",
        response["reset"].as_bool().unwrap_or(false)
    ))
}

/// The tenant's usage reconciliation (`.3.3`; tenant_admin read): the
/// held/settled/overrun/denied picture summed over the ledger rows.
pub async fn run_inspect_usage(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/usage", tenant)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    let aggregate = &response["aggregate"];
    let mut out = format!(
        "tenant {tenant}'s usage — held {:?}, settled {:?}, overrun {:?}, denied {}",
        aggregate["held"],
        aggregate["settled"],
        aggregate["overrun"],
        aggregate["denied"].as_u64().unwrap_or(0),
    );
    for reason in aggregate["denial_reasons"]
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        out.push_str(&format!("\n  denied: {reason}"));
    }
    for thread in response["threads"].as_array().cloned().unwrap_or_default() {
        out.push_str(&format!(
            "\n  {} — held {:?}, settled {:?}, overrun {:?}, denied {}",
            thread["thread_id"].as_str().unwrap_or("?"),
            thread["held"],
            thread["settled"],
            thread["overrun"],
            thread["denied"].as_u64().unwrap_or(0),
        ));
    }
    Ok(out)
}

/// The tenant's spend circuit breaker state (`.3.2`; tenant_admin read).
pub async fn run_inspect_breakers(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/breakers", tenant)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    match &response["breaker"] {
        Value::Null => Ok(format!("tenant {tenant} has no spend breaker armed")),
        Value::Object(b) => Ok(format!(
            "tenant {tenant}'s spend breaker: tripped={} — {}",
            b.get("tripped").and_then(|v| v.as_bool()).unwrap_or(false),
            b.get("tripped_reason")
                .and_then(|v| v.as_str())
                .unwrap_or("armed")
        )),
        _ => Ok(format!("tenant {tenant}'s breaker state: {response}")),
    }
}

/// The tenant's runs with their attempt→incarnation links (`.1.6.2`; tenant_admin).
pub async fn run_inspect_runs(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/runs", tenant)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    let runs = response["runs"].as_array().cloned().unwrap_or_default();
    let mut out = format!("tenant {tenant}'s runs ({}):\n", runs.len());
    for r in runs {
        out.push_str(&format!(
            "  {} — attempt {} — incarnation {} (role {}) — at {}\n",
            r["run_id"].as_str().unwrap_or("?"),
            r["attempt_id"].as_str().unwrap_or("?"),
            r["incarnation_id"].as_str().unwrap_or("?"),
            r["role_id"].as_str().unwrap_or("?"),
            r["created_at"].as_str().unwrap_or("?"),
        ));
    }
    Ok(out)
}

/// The tenant's OPEN ambiguous attempts, with the safe actions for them
/// (`SIGNOFF-REPAIR.4.6.1.1`; ROADMAP §18.5; tenant_admin).
pub async fn run_inspect_ambiguous(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/nodes/ambiguous-attempts", tenant)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format_ambiguous_attempts(tenant, &response))
}

/// The tenant's ACTIVE incidents: open threads under the `incident_review`
/// profile, oldest first (`SIGNOFF-REPAIR.4.6.1.5.1`; ROADMAP §18.5).
pub async fn run_inspect_incidents(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/incidents", tenant)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format_incidents(tenant, &response))
}

/// The text view of `GET /v1/admin/incidents`.
fn format_incidents(tenant: &str, response: &Value) -> String {
    let incidents = response["incidents"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut out = format!(
        "tenant {tenant}'s active incidents ({}):\n",
        incidents.len()
    );
    for i in &incidents {
        out.push_str(&format!(
            "  {} — {} — {} since {} — step {} — {} open challenge(s)\n",
            i["thread_id"].as_str().unwrap_or("?"),
            i["subject"].as_str().unwrap_or("?"),
            i["state"].as_str().unwrap_or("?"),
            i["opened_at"].as_str().unwrap_or("?"),
            i["workflow_step"].as_str().unwrap_or("?"),
            i["open_challenges"].as_u64().unwrap_or(0),
        ));
    }
    out
}

/// The refusals the resolve path answered the tenant's callers, newest first
/// (`SIGNOFF-REPAIR.4.6.1.2`; ROADMAP §18.5 *resolver denials*; tenant_admin).
pub async fn run_inspect_refusals(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let tenant = tenant.or(principal.tenant.as_deref()).ok_or_else(|| {
        CliError::usage("cannot determine the tenant — pass --tenant".to_string())
    })?;
    let client = ApiClient::for_base(&cfg.server_base)?;
    let response = client
        .get_admin(&principal.id, "/v1/admin/resolution-refusals", tenant)
        .await?;
    if json_out {
        return or_json(&response, true);
    }
    Ok(format_resolution_refusals(tenant, &response))
}

/// The text view of `GET /v1/admin/resolution-refusals`. A full page says so,
/// because the route returns at most `limit` rows and older ones exist.
fn format_resolution_refusals(tenant: &str, response: &Value) -> String {
    let refusals = response["refusals"].as_array().cloned().unwrap_or_default();
    let mut out = format!(
        "tenant {tenant}'s resolution refusals ({}):\n",
        refusals.len()
    );
    for r in &refusals {
        out.push_str(&format!(
            "  {} — {} — resource {} — resolver {} — asked by {}\n    {}\n",
            r["refused_at"].as_str().unwrap_or("?"),
            r["kind"].as_str().unwrap_or("?"),
            r["resource_id"].as_str().unwrap_or("?"),
            r["resolver_id"].as_str().unwrap_or("none eligible"),
            r["requested_by"].as_str().unwrap_or("?"),
            r["message"].as_str().unwrap_or("?"),
        ));
    }
    if let Some(limit) = response["limit"].as_u64() {
        if refusals.len() as u64 >= limit {
            out.push_str(&format!(
                "(the newest {limit}; older refusals are not shown)\n"
            ));
        }
    }
    out
}

/// The text view of `GET /v1/admin/nodes/ambiguous-attempts`. The safe actions
/// are printed only when there is something to act on, and the one thing never
/// to do is printed with them, because it is the tempting one.
fn format_ambiguous_attempts(tenant: &str, response: &Value) -> String {
    let attempts = response["attempts"].as_array().cloned().unwrap_or_default();
    let mut out = format!(
        "tenant {tenant}'s open ambiguous attempts ({}):\n",
        attempts.len()
    );
    for a in &attempts {
        out.push_str(&format!(
            "  {} — node {} — op {} — reported {}× since {} (last {})\n    {}\n",
            a["attempt_id"].as_str().unwrap_or("?"),
            a["node_id"].as_str().unwrap_or("?"),
            a["operation_id"].as_str().unwrap_or("?"),
            a["report_count"].as_i64().unwrap_or(0),
            a["first_reported_at"].as_str().unwrap_or("?"),
            a["last_reported_at"].as_str().unwrap_or("?"),
            a["reason"].as_str().unwrap_or("?"),
        ));
        if let (Some(verdict), Some(reason), Some(adjudicated_at)) = (
            a["operator_verdict"].as_str(),
            a["operator_reason"].as_str(),
            a["adjudicated_at"].as_str(),
        ) {
            out.push_str(&format!(
                "    Operator verdict {verdict} recorded at {adjudicated_at}. Awaiting node reconciliation.\n    Reason: {reason}\n"
            ));
        }
    }
    if attempts.is_empty() {
        return out;
    }
    out.push_str("safe actions:\n");
    for action in response["safe_actions"]
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        out.push_str(&format!(
            "  {} ({}): {}\n",
            action["action"].as_str().unwrap_or("?"),
            action["who"].as_str().unwrap_or("?"),
            action["effect"].as_str().unwrap_or("?"),
        ));
    }
    out.push_str(&format!(
        "never: {}\nrunbook: {}\n",
        response["never"].as_str().unwrap_or("?"),
        response["runbook"].as_str().unwrap_or("?"),
    ));
    out
}

#[cfg(test)]
mod tests {
    /// The possible-duplicate authorization and its reason travel together
    /// (`SIGNOFF-REPAIR.4.4.7.2.3`): each without the other is a usage error, a
    /// blank reason is no reason, and the plain replay stays exactly as it was.
    #[test]
    fn a_possible_duplicate_replay_needs_its_reason_and_nothing_else_does() {
        use super::{possible_duplicate_reason, replay_request_body};
        assert_eq!(
            possible_duplicate_reason(true, Some("no charge on the invoice".to_string()))
                .expect("both"),
            Some("no charge on the invoice".to_string())
        );
        assert!(possible_duplicate_reason(true, None).is_err());
        assert!(possible_duplicate_reason(true, Some("  ".to_string())).is_err());
        assert!(possible_duplicate_reason(false, Some("why".to_string())).is_err());
        assert_eq!(
            possible_duplicate_reason(false, None).expect("neither"),
            None
        );

        let plain = replay_request_body("ten_x", "rol_x", "work_evt_x", None);
        assert_eq!(
            plain,
            serde_json::json!({ "tenant_id": "ten_x", "node_id": "rol_x", "command_id": "work_evt_x" })
        );
        let authorized = replay_request_body("ten_x", "rol_x", "work_evt_x", Some("why"));
        assert_eq!(authorized["allow_possible_duplicate"], true);
        assert_eq!(authorized["reason"], "why");
    }

    use super::*;

    #[test]
    fn node_inbox_preserves_delivery_acknowledgement_and_quarantine_facts() {
        let body = serde_json::json!({"rows": [
            {"cursor": 1, "command_id": "work_evt_1", "delivery_state": "queued"},
            {"cursor": 2, "command_id": "work_evt_2", "delivery_state": "revoked",
             "acknowledged_at": "2026-12-13T21:40:00Z"},
            {"cursor": 3, "command_id": "work_evt_3", "delivery_state": "dead_lettered",
             "acknowledged_at": "2026-12-13T21:40:00Z", "quarantine_reason": "invalid input"},
            {"cursor": 4, "command_id": "work_evt_4", "acknowledged_at": "2026-12-13T21:40:00Z"},
            {"cursor": 5, "command_id": "work_evt_5", "acknowledged_at": null},
        ]});

        assert_eq!(
            format_node_inbox("nod_1", &body),
            concat!(
                "node nod_1's inbox (5 rows):\n",
                "  #1 work_evt_1 — queued (no transport acknowledgement)\n",
                "  #2 work_evt_2 — revoked (transport acknowledged)\n",
                "  #3 work_evt_3 — dead_lettered (transport acknowledged) — QUARANTINED (invalid input)\n",
                "  #4 work_evt_4 — delivered\n",
                "  #5 work_evt_5 — undelivered\n",
            )
        );
    }

    #[test]
    fn node_inbox_distinguishes_a_result_refusal_from_other_consumed_rows() {
        let body = serde_json::json!({"rows": [
            {"cursor": 1, "command_id": "work_evt_1", "delivery_state": "consumed",
             "acknowledged_at": "2026-12-13T21:40:00Z"},
            {"cursor": 2, "command_id": "work_evt_2", "delivery_state": "consumed",
             "acknowledged_at": "2026-12-13T21:40:00Z", "result_refusal": {
                 "code": "invalid_transition",
                 "message": "invalid Thread transition: `closed` -(contribute)-> rejected",
             }},
            {"cursor": 3, "command_id": "work_evt_3", "delivery_state": "consumed",
             "acknowledged_at": "2026-12-13T21:40:00Z", "result_refusal": null},
        ]});

        assert_eq!(
            format_node_inbox("nod_1", &body),
            concat!(
                "node nod_1's inbox (3 rows):\n",
                "  #1 work_evt_1 — consumed (transport acknowledged)\n",
                "  #2 work_evt_2 — consumed (transport acknowledged)\n",
                "    Result refused (invalid_transition): invalid Thread transition: `closed` -(contribute)-> rejected\n",
                "  #3 work_evt_3 — consumed (transport acknowledged)\n",
            )
        );
    }

    /// The incident view prints one line per active incident.
    #[test]
    fn the_incident_view_prints_one_line_per_active_incident() {
        let tenant = "ten_00000000-0000-7000-8000-000000000001";
        let body = serde_json::json!({ "incidents": [{
            "thread_id": "thr_1", "subject": "db failover", "state": "open",
            "opened_at": "t0", "workflow_step": "evidence_request", "open_challenges": 2,
        }]});
        let text = format_incidents(tenant, &body);
        assert!(text.contains("active incidents (1)"), "{text}");
        assert!(text.contains(
            "thr_1 — db failover — open since t0 — step evidence_request — 2 open challenge(s)"
        ));
    }

    /// The refusal view names each refusal's kind, resolver and message, says
    /// "none eligible" for `unresolvable_now`, and flags a full page.
    #[test]
    fn the_refusal_view_names_the_kind_and_flags_a_full_page() {
        let tenant = "ten_00000000-0000-7000-8000-000000000001";
        let page = serde_json::json!({
            "refusals": [
                {
                    "refused_at": "t1", "kind": "unresolvable_now", "resource_id": "res_1",
                    "resolver_id": null, "requested_by": "hpr_1", "message": "no resolver",
                },
                {
                    "refused_at": "t0", "kind": "destination_refused", "resource_id": "res_1",
                    "resolver_id": "r0-https-fetcher", "requested_by": "hpr_1",
                    "message": "loopback refused",
                },
            ],
            "limit": 2,
        });
        let text = format_resolution_refusals(tenant, &page);
        assert!(text.contains("resolution refusals (2)"), "{text}");
        assert!(text.contains("t1 — unresolvable_now — resource res_1 — resolver none eligible"));
        assert!(text.contains("resolver r0-https-fetcher — asked by hpr_1\n    loopback refused"));
        assert!(text.contains("(the newest 2; older refusals are not shown)"));

        let short = serde_json::json!({ "refusals": [], "limit": 500 });
        assert!(!format_resolution_refusals(tenant, &short).contains("newest"));
    }

    /// The ambiguous-attempt view prints each open attempt, and the safe actions
    /// with the one forbidden act only when something is open.
    #[test]
    fn the_ambiguous_attempt_view_prints_the_actions_only_when_something_is_open() {
        let tenant = "ten_00000000-0000-7000-8000-000000000001";
        let open = serde_json::json!({
            "attempts": [{
                "attempt_id": "patt_1", "node_id": "nod_1", "operation_id": "op_1",
                "report_count": 2, "first_reported_at": "t0", "last_reported_at": "t1",
                "reason": "no server receipt for operation op_1",
            }],
            "safe_actions": [{
                "action": "provider_status_lookup", "who": "the node's operator",
                "effect": "proves it",
            }],
            "never": "re-fire the provider call to check: it can charge twice",
            "runbook": "docs/runbooks/provider-outage-ambiguous-charge.md",
        });
        let text = format_ambiguous_attempts(tenant, &open);
        assert!(text.contains("open ambiguous attempts (1)"), "{text}");
        assert!(text.contains("patt_1 — node nod_1 — op op_1 — reported 2× since t0 (last t1)"));
        assert!(text.contains("provider_status_lookup (the node's operator): proves it"));
        assert!(text.contains("never: re-fire the provider call to check"));
        assert!(!text.contains("Operator verdict"));

        let none = serde_json::json!({ "attempts": [], "safe_actions": open["safe_actions"] });
        let text = format_ambiguous_attempts(tenant, &none);
        assert_eq!(
            text,
            format!("tenant {tenant}'s open ambiguous attempts (0):\n")
        );
    }

    #[test]
    fn the_ambiguous_attempt_view_shows_an_operator_verdict_awaiting_reconciliation() {
        let body = serde_json::json!({"attempts": [{
            "attempt_id": "patt_1", "node_id": "nod_1", "operation_id": "op_1",
            "report_count": 2, "first_reported_at": "t0", "last_reported_at": "t1",
            "reason": "no server receipt for operation op_1",
            "operator_verdict": "failed_known", "operator_reason": "provider audit shows no request",
            "adjudicated_at": "2026-12-13T21:40:00.123456+00:00",
        }]});

        let text = format_ambiguous_attempts("ten_1", &body);
        assert!(text.contains(
            "no server receipt for operation op_1\n    Operator verdict failed_known recorded at 2026-12-13T21:40:00.123456+00:00. Awaiting node reconciliation.\n    Reason: provider audit shows no request\n"
        ));
    }

    /// Names and raw ids resolve to the same principal; unknown names are a usage
    /// error (never a silent guess).
    #[test]
    fn principal_resolution_accepts_names_and_raw_ids() {
        let mut state = StateFile::default();
        state.principals.insert(
            "alice".to_string(),
            StoredPrincipal {
                kind: "human".to_string(),
                id: "hpr_00000000-0000-7000-8000-000000000001".to_string(),
                tenant: "ten_00000000-0000-7000-8000-000000000001".to_string(),
                server: None,
            },
        );

        let by_name = resolve_principal(&state, "alice").unwrap();
        assert_eq!(by_name.kind, "human");
        assert!(by_name.tenant.is_some());

        let by_id = resolve_principal(&state, "hpr_00000000-0000-7000-8000-000000000001").unwrap();
        assert_eq!(by_id.id, by_name.id);
        assert_eq!(by_id.tenant, by_name.tenant);

        let wrong_kind =
            resolve_principal(&state, "rol_00000000-0000-7000-8000-000000000001").unwrap();
        assert_eq!(wrong_kind.kind, "role");
        assert!(
            wrong_kind.tenant.is_none(),
            "raw ids unknown to the state file carry no tenant"
        );

        assert!(matches!(
            resolve_principal(&state, "nobody"),
            Err(CliError::Usage(_))
        ));
    }

    /// Tenant resolution order: explicit flag → stored thread → principal's tenant.
    #[test]
    fn tenant_resolution_order_is_explicit_then_stored_then_principal() {
        let mut state = StateFile::default();
        state.threads.insert(
            "thr_00000000-0000-7000-8000-000000000001".to_string(),
            StoredThread {
                tenant_id: "ten_00000000-0000-7000-8000-000000000002".to_string(),
                subject: "s".to_string(),
            },
        );
        let principal = PrincipalRef {
            id: "hpr_00000000-0000-7000-8000-000000000001".to_string(),
            kind: "human",
            tenant: Some("ten_00000000-0000-7000-8000-000000000003".to_string()),
        };
        let thread = "thr_00000000-0000-7000-8000-000000000001";

        assert_eq!(
            resolve_tenant(&state, thread, &principal, None).unwrap(),
            "ten_00000000-0000-7000-8000-000000000002",
            "the stored thread record wins over the principal's tenant"
        );
        assert_eq!(
            resolve_tenant(
                &state,
                thread,
                &principal,
                Some("ten_00000000-0000-7000-8000-000000000004")
            )
            .unwrap(),
            "ten_00000000-0000-7000-8000-000000000004",
            "the explicit flag always wins"
        );
        assert!(resolve_tenant(&state, thread, &principal, Some("junk")).is_err());
    }

    /// The state file round-trips through its wire form (disk persistence itself is
    /// exercised by the end-to-end suite against a repo-local state dir).
    #[test]
    fn state_file_round_trips() {
        let mut state = StateFile::default();
        assert_eq!(state.version, 0);
        state.version = 1;
        state.principals.insert(
            "alice".to_string(),
            StoredPrincipal {
                kind: "human".to_string(),
                id: "hpr_00000000-0000-7000-8000-000000000001".to_string(),
                tenant: "ten_00000000-0000-7000-8000-000000000001".to_string(),
                server: None,
            },
        );
        let wire = serde_json::to_string(&state).unwrap();
        let loaded: StateFile = serde_json::from_str(&wire).unwrap();
        assert_eq!(loaded.version, 1);
        assert_eq!(loaded.principals.len(), 1);
        assert_eq!(
            loaded.principals["alice"].id,
            "hpr_00000000-0000-7000-8000-000000000001"
        );
    }
}
