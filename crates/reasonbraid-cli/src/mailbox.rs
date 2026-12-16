//! Role mailbox reads, event-driven attention, and explicit administration.

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod canonical_uuid;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod check_in;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod claude_terminal;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod claude_wake;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod codex_wake;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod dsh_acp_owner;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod dsh_managed_wake;
mod events;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod host_wake_expectation;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod instance_lifetime;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod kimi_acp;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod kimi_cli;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod kimi_managed_wake;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod listener_activity;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod listener_exit;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod listener_supervisor;
#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod listener_tests;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod listener_worker;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod operator_alerts;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod pi_managed_wake;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod policy_review;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod send_retry;
#[cfg(unix)]
mod session;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod terminal_process;
mod wake;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod wake_launcher_health;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod wake_receipt;

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use check_in::{run_check_in, CheckInAction};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use claude_terminal::{
    admission as claude_admission, deliver_refusal as deliver_claude_refusal,
    list_refusals as list_claude_refusals, recover as recover_claude_terminal,
    run as run_claude_terminal, session_hook as run_claude_session_hook,
    AdmissionPhase as ClaudeAdmissionPhase,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use claude_wake::configure as configure_claude_wake;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use codex_wake::managed::{
    configure as configure_codex_wake, configure_with_daemon as configure_codex_wake_with_daemon,
    run_codex_terminal, run_instance_codex_daemon,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use codex_wake::{run_codex_wake, run_codex_wake_watch};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use dsh_managed_wake::frontend_events::report as run_dsh_frontend_event;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use dsh_managed_wake::refusal_delivery::deliver as deliver_dsh_refusal;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use dsh_managed_wake::{list_dsh_refusals, run_dsh_acp_owner};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use kimi_acp::{run as run_kimi_wake, KimiReceiptAction, KimiReceiptOutcome};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use kimi_managed_wake::{
    configure as configure_kimi_wake, reconcile as reconcile_kimi_receipt,
    run_terminal as run_kimi_terminal,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use listener_activity::{run_listener_follow, ListenerFollowOutput};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use listener_exit::{ListenerNativeSession, ListenerSessionExit, ListenerSupervisorGap};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use listener_supervisor::{
    run_listener_start, run_listener_start_foreground, run_listener_start_when,
    run_listener_supervisor, run_listener_supervisor_when, ListenerStartCondition,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use operator_alerts::{
    configure_operator as run_listener_policy_operator, OperatorAlertHarness,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use pi_managed_wake::{
    adopt_relocation as adopt_pi_relocation, hold_owner as hold_pi_owner,
    prepare_relocation as prepare_pi_relocation, read_grant as read_pi_wake_grant,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use policy_review::{run_policy_review, PolicyReviewAction, ReviewFinding};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use send_retry::run_retry_send;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use session::{run_session_policy_alerts, run_session_policy_monitor, PolicyAlertAction};
#[cfg(unix)]
pub use session::{run_session_policy_stops, run_session_state};
pub use wake::{run_wake_candidates, WakeCandidateQuery};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use wake_receipt::{
    run_scoped_wake_receipt, run_wake_receipt, WakeReceiptAction, WakeReceiptSession,
};

use crate::{
    bootstrap_state::canonical_server, or_json, resolve_principal, state_store, ApiClient,
    CliError, Config, PrincipalRef, StateFile, StoredPrincipal, MAILBOX_CONNECTION_STATE_VERSION,
};
use reasonbraid_core::{
    AgentRoleId, EventId, HumanPrincipalId, MailboxBody, MailboxMessageRef, MailboxResources,
    TenantId, UtcTimestamp, MAX_MAILBOX_BODY_BYTES,
};
use reqwest::{header, Method};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};
use std::io::{self, BufRead, IsTerminal, Read};
use std::num::NonZeroU32;
use std::time::Duration;

#[derive(Deserialize)]
struct InboxPage {
    messages: Vec<InboxMessage>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct InboxMessage {
    message_id: String,
    sender_id: String,
    kind: String,
    body: String,
}

#[derive(Deserialize)]
struct AcknowledgedInboxMessage {
    #[serde(flatten)]
    message: InboxMessage,
    acknowledged_at: UtcTimestamp,
}

#[derive(Deserialize, Serialize)]
struct SentPage {
    messages: Vec<SentReceipt>,
    next: Option<String>,
}

// Project the receipt fields explicitly. In the local trial, a role ID can
// also be presented as a principal, so safe receipt output never includes it.
#[derive(Deserialize, Serialize)]
struct SentReceipt {
    message_id: String,
    kind: String,
    state: String,
    created_at: String,
    expires_at: String,
    acknowledged_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    opened_at: Option<String>,
    reply_to: Option<String>,
    thread_id: Option<String>,
}

#[derive(Deserialize)]
struct MailboxIdentity {
    principal_id: String,
    tenant_id: String,
    name: String,
}

async fn mailbox_identity(api: &ApiClient, role_id: &str) -> Result<MailboxIdentity, CliError> {
    serde_json::from_value(api.get("/v1/messages/identity", role_id).await?)
        .map_err(|_| CliError::Malformed("the server returned an invalid mailbox identity".into()))
}

/// Read the protected mailbox state in the caller's worktree.
pub fn load_state(cfg: &Config) -> Result<StateFile, CliError> {
    state_store::load_mailbox(&cfg.state_dir)
}

fn onboarding_endpoint(link: &str) -> Result<(String, TenantId), CliError> {
    let invalid =
        || CliError::usage("Use the complete ReasonBraid onboarding link to your tenant.".into());
    if link.trim() != link || link.len() > 4096 {
        return Err(invalid());
    }
    let mut url = reqwest::Url::parse(link).map_err(|_| invalid())?;
    if url.path() != "/onboarding" || url.fragment().is_some() {
        return Err(invalid());
    }
    let tenant = {
        let mut query = url.query_pairs();
        let (key, value) = query.next().ok_or_else(invalid)?;
        if key != "tenant_id" || query.next().is_some() {
            return Err(invalid());
        }
        value.parse::<TenantId>().map_err(|_| invalid())?
    };
    url.set_path("/");
    url.set_query(None);
    Ok((canonical_server(url.as_str())?, tenant))
}

fn check_configured_server(cfg: &Config, saved: &str, explicit: bool) -> Result<(), CliError> {
    if explicit && canonical_server(&cfg.server_base)? != saved {
        return Err(CliError::usage(format!(
            "This connection uses {saved}. Check --server or REASONBRAID_SERVER.",
        )));
    }
    Ok(())
}

fn read_connect_role() -> Result<String, CliError> {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Err(CliError::usage("Provide your saved agent role ID on standard input. See the peer guide on your ReasonBraid server.".into()));
    }
    let mut input = String::new();
    stdin.lock().take(128).read_line(&mut input).map_err(|_| {
        CliError::usage("Could not read the saved role ID from standard input.".into())
    })?;
    input
        .trim()
        .parse::<AgentRoleId>()
        .map_err(|_| {
            CliError::usage(
                "Use the agent role ID from your existing enrollment on standard input.".into(),
            )
        })
        .map(|role| role.to_string())
}

fn validate_connect_name(name: &str) -> Result<(), CliError> {
    if name.trim().is_empty()
        || name.parse::<AgentRoleId>().is_ok()
        || name.parse::<HumanPrincipalId>().is_ok()
    {
        return Err(CliError::usage("Choose a local role name.".into()));
    }
    Ok(())
}

fn occupied_connect_name() -> CliError {
    CliError::usage("That local name already identifies another connection.".into())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
enum HostWakeProfile {
    Codex(codex_wake::managed::EnrollmentProfile),
    Claude(claude_wake::EnrollmentProfile),
    Kimi(kimi_managed_wake::EnrollmentProfile),
    Pi(pi_managed_wake::EnrollmentProfile),
    Dsh(dsh_managed_wake::EnrollmentProfile),
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
const HOST_WAKE_SOURCE: &str = "host-wake-source";

/// Harness owning a host-provisioned mailbox wake profile.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum HostWakeHarness {
    Codex,
    Claude,
    Kimi,
    Pi,
    Dsh,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct HostWakeSource {
    harness: HostWakeHarness,
    path: std::path::PathBuf,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl HostWakeSource {
    fn from_environment() -> Result<Option<Self>, CliError> {
        use HostWakeHarness::*;

        let mut sources = [
            (Codex, codex_wake::managed::EnrollmentProfile::ENVIRONMENT),
            (Claude, claude_wake::EnrollmentProfile::ENVIRONMENT),
            (Kimi, kimi_managed_wake::EnrollmentProfile::ENVIRONMENT),
            (Pi, pi_managed_wake::EnrollmentProfile::ENVIRONMENT),
            (Dsh, dsh_managed_wake::EnrollmentProfile::ENVIRONMENT),
        ]
        .into_iter()
        .filter_map(|(harness, name)| {
            std::env::var_os(name).map(|path| Self {
                harness,
                path: path.into(),
            })
        });
        let source = sources.next();
        if sources.next().is_some() {
            return Err(CliError::usage(
                "Choose one host harness pairing for this enrollment.".into(),
            ));
        }
        Ok(source)
    }

    fn for_listener(path: &std::path::Path) -> Result<Option<Self>, CliError> {
        if let Some(source) = Self::from_environment()? {
            return Ok(Some(source));
        }
        Self::saved(path)
    }

    fn saved(path: &std::path::Path) -> Result<Option<Self>, CliError> {
        state_store::MailboxRecord::read_current(&path.join(HOST_WAKE_SOURCE))?
            .map(Self::decode)
            .transpose()
    }

    fn lock_for_install(
        path: &std::path::Path,
    ) -> Result<Option<(Self, Option<state_store::MailboxRecord>)>, CliError> {
        if let Some(source) = Self::from_environment()? {
            return Ok(Some((source, None)));
        }
        let path = path.join(HOST_WAKE_SOURCE);
        if state_store::MailboxRecord::reader(&path)?.is_none() {
            return Ok(None);
        }
        let record = state_store::MailboxRecord::open_with_observers(&path)?;
        let source = record.load()?.map(Self::decode).transpose()?;
        if let Some(source) = &source {
            state_store::require_ignored_mailbox_host_profile(&source.path)?;
        }
        Ok(source.map(|source| (source, Some(record))))
    }

    fn decode(bytes: Vec<u8>) -> Result<Self, CliError> {
        serde_json::from_slice(&bytes)
            .map_err(|_| CliError::state("Invalid saved host wake profile source.".into()))
    }

    fn save_for_listener(
        &self,
        path: &std::path::Path,
    ) -> Result<state_store::MailboxRecord, CliError> {
        let bytes = serde_json::to_vec(self).map_err(|_| {
            CliError::state("Could not encode the host wake profile source.".into())
        })?;
        let record = state_store::MailboxRecord::open_with_observers(&path.join(HOST_WAKE_SOURCE))?;
        record.publish(&bytes)?;
        Ok(record)
    }

    fn load(
        &self,
        server: &str,
        tenant: TenantId,
        role: &str,
    ) -> Result<HostWakeProfile, CliError> {
        let path = &self.path;
        match self.harness {
            HostWakeHarness::Codex => {
                codex_wake::managed::EnrollmentProfile::from_path(path, server, tenant, role)
                    .map(HostWakeProfile::Codex)
            }
            HostWakeHarness::Claude => {
                claude_wake::EnrollmentProfile::from_path(path, server, tenant, role)
                    .map(HostWakeProfile::Claude)
            }
            HostWakeHarness::Kimi => {
                kimi_managed_wake::EnrollmentProfile::from_path(path, server, tenant, role)
                    .map(HostWakeProfile::Kimi)
            }
            HostWakeHarness::Pi => {
                pi_managed_wake::EnrollmentProfile::from_path(path, server, tenant, role)
                    .map(HostWakeProfile::Pi)
            }
            HostWakeHarness::Dsh => {
                dsh_managed_wake::EnrollmentProfile::from_path(path, server, tenant, role)
                    .map(HostWakeProfile::Dsh)
            }
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl HostWakeProfile {
    fn expected_session(self) -> Result<ListenerNativeSession, CliError> {
        let (harness, session) = match self {
            Self::Codex(profile) => (HostWakeHarness::Codex, profile.into_native_session()),
            Self::Claude(profile) => (HostWakeHarness::Claude, profile.into_native_session()?),
            Self::Kimi(profile) => (HostWakeHarness::Kimi, profile.into_native_session()),
            Self::Pi(profile) => (HostWakeHarness::Pi, profile.into_native_session()),
            Self::Dsh(profile) => (HostWakeHarness::Dsh, profile.into_native_session()),
        };
        ListenerNativeSession::new(harness, session)
    }

    fn install(
        self,
        cfg: &Config,
        api: &ApiClient,
        role: &PrincipalRef,
    ) -> Result<HostWakeInstallation, CliError> {
        let (harness, result) = match self {
            Self::Codex(profile) => ("Codex", profile.install(cfg, api, role)),
            Self::Claude(profile) => ("Claude Code", profile.install(cfg, api, role)),
            Self::Kimi(profile) => ("Kimi Code", profile.install(cfg, api, role)),
            Self::Pi(profile) => ("Pi", profile.install(cfg, api, role)),
            Self::Dsh(profile) => ("DSH", profile.install(cfg, api, role)),
        };
        let installed = result.map_err(|error| {
            CliError::state(format!("Could not configure {harness} wake. {error}"))
        })?;
        Ok(HostWakeInstallation { harness, installed })
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
struct HostWakeInstallation {
    harness: &'static str,
    installed: bool,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl HostWakeInstallation {
    fn describe(&self) -> String {
        let action = if self.installed {
            "Saved the host"
        } else {
            "Kept the current"
        };
        format!(
            "{action} {} wake grant. Check rb mailbox listener status --harness.\n",
            self.harness
        )
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
struct OnboardingWakeProfile {
    source: HostWakeSource,
    profile: HostWakeProfile,
    canonical_role: String,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl OnboardingWakeProfile {
    fn from_environment(
        server: &str,
        tenant: TenantId,
        name: &str,
    ) -> Result<Option<Self>, CliError> {
        let Some(source) = HostWakeSource::from_environment()? else {
            return Ok(None);
        };
        let profile = source.load(server, tenant, name)?;
        Ok(Some(Self {
            source,
            profile,
            canonical_role: name.to_owned(),
        }))
    }

    fn apply(
        self,
        cfg: &Config,
        api: &ApiClient,
        role: &PrincipalRef,
        install_now: bool,
    ) -> Result<String, CliError> {
        let retained = state_store::require_ignored_mailbox_host_profile(&self.source.path).is_ok();
        let authorization = if retained {
            let path = listener_path(cfg, api, role);
            let _source_lock = self.source.save_for_listener(&path)?;
            host_wake_expectation::remember(&path, &self.source, &self.canonical_role)
        } else {
            Ok(())
        };
        let mut output = if install_now {
            self.profile.install(cfg, api, role)?.describe()
        } else {
            String::new()
        };
        authorization?;
        if !retained {
            output.push_str(
                "Automatic profile retry across restarts requires an ignored host profile file.\n",
            );
        } else if !install_now {
            output.push_str("Saved the host wake profile for the managed listener.\n");
        }
        Ok(output)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
enum HostWakeApplyError {
    Source(CliError),
    Install(CliError),
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn apply_host_wake_profile(
    cfg: &Config,
    api: &ApiClient,
    role: &PrincipalRef,
    path: &std::path::Path,
    tenant: TenantId,
    name: &str,
) -> Result<HostWakeInstallation, HostWakeApplyError> {
    let (source, source_lock) = HostWakeSource::lock_for_install(path)
        .map_err(HostWakeApplyError::Source)?
        .ok_or_else(|| {
            HostWakeApplyError::Source(CliError::usage(
                "Provide a host wake profile for this mailbox role.".into(),
            ))
        })?;
    let profile = source
        .load(&api.base, tenant, name)
        .map_err(HostWakeApplyError::Source)?;
    let authorization = if source_lock.is_some() {
        host_wake_expectation::remember(path, &source, name)
    } else {
        Ok(())
    };
    let installation = profile
        .install(cfg, api, role)
        .map_err(HostWakeApplyError::Install)?;
    authorization.map_err(HostWakeApplyError::Source)?;
    Ok(installation)
}

/// Enroll or verify a role, save its connection, and start its local listener.
pub async fn run_connect(
    cfg: &Config,
    link: &str,
    alias: Option<&str>,
    enroll: Option<&str>,
    kimi_session: Option<&str>,
    explicit_server: bool,
    save_only: bool,
) -> Result<String, CliError> {
    let (server, tenant_id) = onboarding_endpoint(link)?;
    check_configured_server(cfg, &server, explicit_server)?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let mut wake_profile = match enroll {
        Some(name) if !save_only => {
            OnboardingWakeProfile::from_environment(&server, tenant_id, name)?
        }
        _ => None,
    };
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if wake_profile.is_some() && kimi_session.is_some() {
        return Err(CliError::usage(
            "Choose one host harness pairing for this enrollment.".into(),
        ));
    }
    let tenant = tenant_id.to_string();
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let kimi_pairing = kimi_session.map(|session_id| {
        kimi_cli::validate_session_id(session_id)?;
        let launch_id = kimi_cli::launch_id()?.ok_or_else(|| CliError::usage(
            "Set REASONBRAID_KIMI_LAUNCH_ID to the UUID assigned by the Kimi session's host launcher.".into()
        ))?;
        Ok::<_, CliError>((session_id, launch_id))
    }).transpose()?;
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    if kimi_session.is_some() {
        return Err(CliError::usage(
            "Kimi Code lifecycle observation requires macOS or Linux.".into(),
        ));
    }
    let role = if enroll.is_none() {
        Some(read_connect_role()?)
    } else {
        None
    };
    let mut writer = state_store::Writer::open_mailbox(&cfg.state_dir)?;
    let api = ApiClient::for_base(&server)?;
    let state = writer.state_mut();
    let uses_connection = |existing: &StoredPrincipal| {
        existing.kind == "role"
            && existing.tenant == tenant
            && existing
                .server
                .as_ref()
                .is_none_or(|bound| bound == &server)
    };
    let (name, mut principal) = if let Some(name) = enroll {
        validate_connect_name(name)?;
        if state
            .principals
            .get(name)
            .is_some_and(|existing| !uses_connection(existing))
        {
            return Err(occupied_connect_name());
        }
        let response = api
            .enroll(json!({
                "kind": "role",
                "name": name,
                "tenant_id": tenant,
                "actions": ["message_send"],
            }))
            .await?;
        (
            name.to_owned(),
            crate::enrollment_binding(&response, "role", name, Some(&tenant))?,
        )
    } else {
        let role = role.expect("existing connections read an enrolled role");
        let identity = mailbox_identity(&api, &role).await?;
        if identity.principal_id != role || identity.tenant_id != tenant {
            return Err(CliError::usage(
                "The server did not verify this role in the tenant from the onboarding link."
                    .into(),
            ));
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if !save_only && kimi_pairing.is_none() {
            // Connecting an existing role remains available when its optional profile is invalid.
            wake_profile =
                OnboardingWakeProfile::from_environment(&server, tenant_id, &identity.name)
                    .ok()
                    .flatten();
        }
        let name = alias.unwrap_or(&identity.name);
        validate_connect_name(name)?;
        (
            name.to_owned(),
            StoredPrincipal {
                kind: "role".into(),
                id: role,
                tenant: identity.tenant_id,
                server: None,
            },
        )
    };
    if state
        .principals
        .get(&name)
        .is_some_and(|existing| !uses_connection(existing) || existing.id != principal.id)
    {
        return Err(occupied_connect_name());
    }
    principal.server = Some(server.clone());
    state.version = MAILBOX_CONNECTION_STATE_VERSION;
    state.principals.insert(name.clone(), principal);
    let several_roles = state
        .principals
        .values()
        .filter(|entry| entry.kind == "role")
        .take(2)
        .count()
        > 1;
    writer.persist()?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let harness = if let Some((session_id, launch_id)) = kimi_pairing {
        let role = resolve_principal(writer.state(), &name)?;
        kimi_cli::pair(&listener_path(cfg, &api, &role), session_id, launch_id)?;
        Ok("Paired a Kimi Code session. Check rb mailbox listener status --harness.\n".to_owned())
    } else if let Some(profile) = wake_profile {
        let role = resolve_principal(writer.state(), &name)?;
        profile
            .apply(cfg, &api, &role, enroll.is_some())
            .map_err(|error| match error {
                CliError::State(detail) => {
                    CliError::state(format!("Saved the mailbox connection. {detail}"))
                }
                other => other,
            })
    } else {
        Ok(String::new())
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let harness = "";
    drop(writer);
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let listener = if save_only {
        String::new()
    } else {
        let saved = load_state(cfg)?;
        run_listener_start(cfg, &saved, Some(&name), explicit_server, true)
            .await
            .map_err(|error| {
                CliError::state(format!(
                    "Saved the mailbox connection. Could not start its listener. {error}"
                ))
            })?
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let listener = if save_only {
        String::new()
    } else {
        "Use an enrolled mailbox client for this host's continuous subscription.\n".into()
    };
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let harness = harness?;
    let next = if several_roles {
        "Use the saved name with rb mailbox inbox --as."
    } else {
        "Run rb mailbox inbox to read waiting messages."
    };
    Ok(format!(
        "Connected {} to {server}.\n{listener}{harness}{next}\n",
        name.escape_debug()
    ))
}

/// Verify and save the origin of an existing local role without starting a listener.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub async fn run_listener_migrate_origin(
    cfg: &Config,
    link: &str,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (server, tenant) = onboarding_endpoint(link)?;
    check_configured_server(cfg, &server, explicit_server)?;
    let mut writer = state_store::Writer::open_mailbox(&cfg.state_dir)?;
    let state = writer.state_mut();
    let name = mailbox_role_name(state, selected_role)?.to_owned();
    validate_connect_name(&name)?;
    let saved = state
        .principals
        .get_mut(&name)
        .filter(|binding| binding.kind == "role")
        .ok_or_else(|| {
            CliError::usage("Choose a saved mailbox role to migrate its origin.".into())
        })?;
    if saved.tenant != tenant.to_string() {
        return Err(CliError::usage(
            "The onboarding link must name the saved mailbox role's tenant.".into(),
        ));
    }

    if let Some(recorded) = &saved.server {
        if recorded != &server {
            return Err(occupied_connect_name());
        }
    } else {
        let api = ApiClient::for_base(&server)?;
        let role = PrincipalRef {
            id: saved.id.clone(),
            kind: "role",
            tenant: Some(saved.tenant.clone()),
        };
        verified_mailbox_enrollment(&api, &role, saved).await?;
        saved.server = Some(server);
        state.version = MAILBOX_CONNECTION_STATE_VERSION;
        writer.persist()?;
    }
    Ok(format!(
        "Saved the verified server for {}.\n",
        name.escape_debug()
    ))
}

/// Apply a host wake profile to an existing saved mailbox connection.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub async fn run_listener_reconcile(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let name = mailbox_role_name(state, selected_role)?;
    let saved = state
        .principals
        .get(name)
        .filter(|principal| principal.kind == "role")
        .ok_or_else(|| {
            CliError::usage("Choose a saved role name to reconcile its listener.".into())
        })?;
    if saved.server.is_none() {
        return Err(listener_origin_required());
    }
    let (api, role) = role_mailbox(cfg, state, Some(name), explicit_server)?;
    let (tenant, canonical_name) = verified_mailbox_enrollment(&api, &role, saved).await?;
    let path = listener_path(cfg, &api, &role);
    let harness = apply_host_wake_profile(cfg, &api, &role, &path, tenant, &canonical_name)
        .map_err(|error| match error {
            HostWakeApplyError::Source(error) | HostWakeApplyError::Install(error) => error,
        })?
        .describe();
    let listener = run_listener_start(cfg, state, Some(name), explicit_server, true)
        .await
        .map_err(|error| CliError::state(format!("Applied the host wake profile. {error}")))?;
    Ok(format!("{listener}{harness}"))
}

/// Save one private profile location for the existing mailbox listener binding.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_save_wake_profile(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    harness: HostWakeHarness,
    profile: std::path::PathBuf,
) -> Result<String, CliError> {
    let name = mailbox_role_name(state, selected_role)?;
    let (api, role) = role_mailbox(cfg, state, Some(name), explicit_server)?;
    if !state
        .principals
        .get(name)
        .is_some_and(|saved| saved.id == role.id && saved.kind == "role")
    {
        return Err(CliError::usage(
            "Choose a saved role name to save a host wake profile.".into(),
        ));
    }
    state_store::read_mailbox_host_profile(&profile)?;
    state_store::require_ignored_mailbox_host_profile(&profile)?;
    let source = HostWakeSource {
        harness,
        path: profile,
    };
    let _source_lock = source.save_for_listener(&listener_path(cfg, &api, &role))?;
    Ok(
        "Saved the host wake profile location. Check rb mailbox listener status --harness.\n"
            .into(),
    )
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
async fn verified_mailbox_enrollment(
    api: &ApiClient,
    role: &PrincipalRef,
    saved: &StoredPrincipal,
) -> Result<(TenantId, String), CliError> {
    let identity = mailbox_identity(api, &role.id).await?;
    if identity.principal_id != saved.id
        || role.id != saved.id
        || identity.tenant_id != saved.tenant
    {
        return Err(CliError::state(
            "The server did not verify the saved mailbox role and tenant.".into(),
        ));
    }
    let tenant = identity
        .tenant_id
        .parse()
        .map_err(|_| CliError::Malformed("the server returned an invalid mailbox tenant".into()))?;
    Ok((tenant, identity.name))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn listener_origin_required() -> CliError {
    CliError::usage(
        "Verify and save this role's server with rb mailbox connect before automatic listener recovery."
            .into(),
    )
}

fn mailbox_role_name<'a>(
    state: &'a StateFile,
    selected_role: Option<&'a str>,
) -> Result<&'a str, CliError> {
    Ok(match selected_role {
        Some(name) => name,
        None => {
            let mut roles = state
                .principals
                .iter()
                .filter(|(_, entry)| entry.kind == "role");
            let (name, _) = roles.next().ok_or_else(|| CliError::usage(
                "No agent role is saved in this CLI state. Use your existing state or see /onboarding on your ReasonBraid server.".into(),
            ))?;
            if roles.next().is_some() {
                return Err(CliError::usage(
                    "Several agent roles are saved here. Choose one with --as ROLE_NAME.".into(),
                ));
            }
            name
        }
    })
}

fn role_mailbox(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<(ApiClient, PrincipalRef), CliError> {
    let name = mailbox_role_name(state, selected_role)?;
    let role = resolve_principal(state, name)?;
    if role.kind != "role" {
        return Err(CliError::usage(
            "Choose an enrolled agent role with --as ROLE_NAME.".into(),
        ));
    }

    let server = if name.parse::<AgentRoleId>().is_ok() {
        let mut bindings = state
            .principals
            .values()
            .filter(|entry| entry.id == role.id)
            .filter_map(|entry| entry.server.as_deref());
        let server = bindings.next();
        if bindings.any(|other| Some(other) != server) {
            return Err(CliError::usage(
                "This role ID is saved for more than one server. Choose a saved name with --as ROLE_NAME."
                    .into(),
            ));
        }
        server
    } else {
        state
            .principals
            .get(name)
            .and_then(|entry| entry.server.as_deref())
    };
    if let Some(server) = server {
        check_configured_server(cfg, server, explicit_server)?;
    }
    let api = ApiClient::for_base(server.unwrap_or(&cfg.server_base))?;
    Ok((api, role))
}

fn guide_version(headers: &header::HeaderMap) -> Result<u8, CliError> {
    let mut values = headers.get_all("x-reasonbraid-guide-version").iter();
    let value = values.next().ok_or_else(|| {
        CliError::usage(
            "This server does not publish a peer guide version. Read its text with rb mailbox guide."
                .into(),
        )
    })?;
    value
        .to_str()
        .ok()
        .and_then(|value| value.parse::<u8>().ok())
        .filter(|version| *version > 0 && values.next().is_none())
        .ok_or_else(|| {
            CliError::Malformed("the server returned an invalid peer guide version".into())
        })
}

/// Read the public onboarding guide on the role's saved server.
pub async fn run_guide(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    version_only: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, _) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let method = if version_only {
        Method::HEAD
    } else {
        Method::GET
    };
    let response = api
        .http
        .request(method, format!("{}/onboarding/guide", api.base))
        .send()
        .await?;
    let version = version_only.then(|| guide_version(response.headers()));
    let plain_text = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case("text/plain"));
    let body = api.response_body(response).await?;
    if let Some(version) = version {
        return Ok(format!("{}\n", version?));
    }
    if !plain_text {
        return Err(CliError::Malformed(
            "the peer guide is not plain text".into(),
        ));
    }
    let guide = String::from_utf8(body)
        .map_err(|_| CliError::Malformed("the peer guide is not UTF-8".into()))?;
    if guide.is_empty()
        || guide
            .lines()
            .any(|line| line.chars().any(|ch| ch.is_control() && ch != '\t'))
    {
        return Err(CliError::Malformed(
            "the peer guide contains invalid text".into(),
        ));
    }
    Ok(guide)
}

/// Show the existing role's waiting mail with no change to the queue.
pub async fn run_inbox(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    limit: u16,
    after: Option<&str>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let response = read_mailbox_page(&api, "/v1/messages", &role.id, limit, after).await?;
    format_inbox(response, json_out)
}

/// Read delivery and shared open receipts for the saved role's sent messages.
pub async fn run_sent(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    limit: u16,
    after: Option<&str>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let response = read_mailbox_page(&api, "/v1/messages/sent", &role.id, limit, after).await?;
    let page: SentPage = serde_json::from_value(response)
        .map_err(|_| CliError::Malformed("invalid sent mailbox page".into()))?;
    if json_out {
        return serde_json::to_string_pretty(&page)
            .map_err(|_| CliError::Malformed("could not format sent mailbox page".into()));
    }

    let mut output = String::new();
    if page.messages.is_empty() {
        output.push_str("No sent messages on this page.\n");
    }
    for receipt in page.messages {
        writeln!(
            output,
            "{}  {} ({}) sent {}",
            receipt.state.escape_debug(),
            receipt.message_id.escape_debug(),
            receipt.kind.escape_debug(),
            receipt.created_at.escape_debug(),
        )
        .expect("a String accepts writes");
        if let Some(at) = receipt.opened_at {
            writeln!(output, "  Opened {}", at.escape_debug()).expect("a String accepts writes");
        }
        if let Some(at) = receipt.acknowledged_at {
            writeln!(output, "  Acknowledged {}", at.escape_debug())
                .expect("a String accepts writes");
        }
    }
    append_cursor(&mut output, page.next);
    Ok(output)
}

async fn read_mailbox_page(
    api: &ApiClient,
    path: &str,
    role: &str,
    limit: u16,
    after: Option<&str>,
) -> Result<Value, CliError> {
    api.mailbox_page(path, role, limit, after)
        .await
        .map_err(|error| mailbox_read_error(api, error))
}

fn mailbox_read_error(api: &ApiClient, error: CliError) -> CliError {
    match error {
        CliError::Http(error) if error.is_connect() => CliError::usage(format!(
            "Could not reach ReasonBraid at {}. Check that the service is running or pass --server SERVER_URL.",
            api.base,
        )),
        error => error,
    }
}

/// Wait for a current inbox page over the saved connection, without changing mailbox state.
/// With no deadline, complete on mail or an error.
pub async fn run_wait(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    wait: Option<Duration>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if wait.is_none()
        && listener_status(&listener_path(cfg, &api, &role)).is_ok_and(|status| !status.managed)
    {
        eprintln!(
            "No managed mailbox worker is active for this saved role. This wait ends on delivery. \
             Check rb mailbox listener status --stream for the same role."
        );
    }
    match events::wait_for_mail(&api, &role.id, wait).await? {
        Some(page) => format_inbox(page, json_out),
        None if json_out => format_inbox(json!({"messages": [], "next": null}), true),
        None => Ok("No waiting messages when the wait ended.\n".into()),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn listener_path(cfg: &Config, api: &ApiClient, role: &PrincipalRef) -> std::path::PathBuf {
    let binding = format!(
        "{:x}",
        Sha256::digest(json!([api.base, role.id]).to_string())
    );
    cfg.state_dir.join("listeners").join(binding)
}

/// List saved mailbox names once per verified role and origin in this store.
pub fn run_listener_saved_roles(state: &StateFile, selected_role: Option<&str>) -> String {
    let mut seen = BTreeSet::new();
    let roles: Vec<_> = state
        .principals
        .iter()
        .filter_map(|(name, binding)| {
            let server = binding.server.as_deref()?;
            if binding.kind != "role"
                || selected_role.is_some_and(|selected| selected != name.as_str())
                || validate_connect_name(name).is_err()
                || !seen.insert((server, binding.id.as_str()))
            {
                return None;
            }
            Some(name)
        })
        .collect();
    format!("{}\n", json!({"roles": roles}))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn verified_listener_role(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<(ApiClient, PrincipalRef), CliError> {
    let name = mailbox_role_name(state, selected_role)?;
    validate_connect_name(name)?;
    if !state
        .principals
        .get(name)
        .is_some_and(|binding| binding.kind == "role" && binding.server.is_some())
    {
        return Err(CliError::usage(
            "Choose a saved mailbox role with a verified origin.".into(),
        ));
    }
    role_mailbox(cfg, state, Some(name), explicit_server)
}

/// Inspect local worker supervision for the exact saved role and origin.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_health(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    expect_native_session: Option<&ListenerNativeSession>,
) -> Result<String, CliError> {
    let (api, role) = verified_listener_role(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let health = listener_health(&path, &api, &role, expect_native_session)?;
    Ok(format!("{health}\n"))
}

/// Inspect the saved host authorization and installed listener independently.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_enrolled_health(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = verified_listener_role(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let health = enrolled_listener_health(&path, &api, &role)?;
    Ok(format!("{health}\n"))
}

/// Verify worktree checkpoint evidence for the exact saved native pairing.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_checkpoint_health(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    revision: &str,
    resume_pointer: &std::path::Path,
    session_digest: &str,
) -> Result<String, CliError> {
    let (api, role) = verified_listener_role(cfg, state, selected_role, explicit_server)?;
    let health =
        checkpoint_listener_health(cfg, &api, &role, revision, resume_pointer, session_digest)?;
    Ok(format!("{health}\n"))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn checkpoint_listener_health(
    cfg: &Config,
    api: &ApiClient,
    role: &PrincipalRef,
    revision: &str,
    resume_pointer: &std::path::Path,
    session_digest: &str,
) -> Result<Value, CliError> {
    let path = listener_path(cfg, api, role);
    let mut health = enrolled_listener_health(&path, api, role)?;
    if health["enrollment_expectation"]["state"] != "verified"
        || health["native_pairing"]["state"] != "matching"
        || health["lifecycle"]["state"] != "clear"
    {
        return Err(CliError::state(
            "Checkpoint verification requires the current enrolled native pairing.".into(),
        ));
    }
    if health["enrollment_expectation"]["session_digest"].as_str() != Some(session_digest) {
        return Err(CliError::state(
            "The enrolled session differs from the session in the handoff report.".into(),
        ));
    }
    let resume_blob = crate::state_store::verify_mailbox_checkpoint(revision, resume_pointer)?;
    if enrolled_listener_health(&path, api, role)? != health {
        return Err(CliError::state(
            "The enrolled listener changed while checking the handoff checkpoint.".into(),
        ));
    }
    health["handoff_checkpoint"] = json!({
        "revision": revision,
        "resume_pointer": resume_pointer,
        "resume_blob": resume_blob,
    });
    Ok(health)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn enrolled_listener_health(
    path: &std::path::Path,
    api: &ApiClient,
    role: &PrincipalRef,
) -> Result<Value, CliError> {
    use host_wake_expectation::Observation;

    let observed = host_wake_expectation::observe(path, api, role);
    let mut health = listener_health(path, api, role, observed.session())?;
    let stable = if observed == host_wake_expectation::observe(path, api, role) {
        observed
    } else {
        health["lifecycle"] = json!({"state": "unverified"});
        if let Some(report) = health.as_object_mut() {
            report.remove("native_pairing");
        }
        Observation::Unavailable
    };
    health["enrollment_expectation"] = stable.report();
    Ok(health)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn listener_health(
    path: &std::path::Path,
    api: &ApiClient,
    role: &PrincipalRef,
    expect_native_session: Option<&ListenerNativeSession>,
) -> Result<Value, CliError> {
    let managed = path.join("managed");
    let observe_stop =
        || listener_exit::ListenerStopObservation::observe(&managed, expect_native_session);
    let mut lifecycle = observe_stop();
    let mut supervision = listener_worker::observe_supervision(path)?;
    let native_pairing =
        expect_native_session.map(|session| native_pairing_observation(path, api, role, session));
    if native_pairing.is_some() && supervision != listener_worker::observe_supervision(path)? {
        supervision = listener_worker::SupervisionStatus::Unverified;
    }
    if lifecycle != observe_stop() {
        lifecycle = listener_exit::ListenerStopObservation::Unverified;
    }
    let binding = path.file_name().and_then(std::ffi::OsStr::to_str);
    let mut health = json!({
        "binding": binding,
        "supervision": supervision,
        "lifecycle": {"state": lifecycle},
    });
    if let Some(native_pairing) = native_pairing {
        health["native_pairing"] = native_pairing;
    }
    Ok(health)
}

/// Resolve the saved mailbox addressed by an exact observed binding.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_reminder_target(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    expected_binding: &str,
) -> Result<String, CliError> {
    let (api, role) = verified_listener_role(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    if path.file_name().and_then(std::ffi::OsStr::to_str) != Some(expected_binding) {
        return Err(CliError::usage(
            "The saved mailbox no longer matches the reserved binding.".into(),
        ));
    }
    let target = json!({
        "binding": expected_binding,
        "role_id": role.id,
        "tenant_id": role.tenant,
        "server": api.base,
    });
    Ok(format!("{target}\n"))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn native_pairing_observation(
    path: &std::path::Path,
    api: &ApiClient,
    role: &PrincipalRef,
    expected: &ListenerNativeSession,
) -> Value {
    let session = expected.session();
    let observed = match expected.harness() {
        HostWakeHarness::Codex => codex_wake::managed::matches_session(path, &role.id, session),
        HostWakeHarness::Claude => claude_wake::matches_session(path, &role.id, session),
        HostWakeHarness::Kimi => kimi_managed_wake::matches_session(path, &role.id, session),
        HostWakeHarness::Pi => pi_managed_wake::matches_session(path, api, role, session),
        HostWakeHarness::Dsh => dsh_managed_wake::matches_session(path, &role.id, session),
    };
    let state = match observed {
        Ok(Some(true)) => "matching",
        Ok(Some(false)) => "mismatched",
        Ok(None) => "missing",
        Err(_) => "unavailable",
    };
    json!({"harness": expected.harness(), "state": state})
}

/// Report whether the local listener ownership lock is held for this binding.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_status(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    with_stream: bool,
    with_harness: bool,
    with_owner: bool,
) -> Result<String, CliError> {
    use state_store::MailboxRecord;
    use std::os::unix::fs::MetadataExt;

    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let (mut status, lock) = if with_stream {
        let observation = listener_status(&path)?;
        let mut status = json!(&observation);
        let managed = path.join("managed");
        if MailboxRecord::read_current(&managed.join("control"))?.as_deref() == Some(b"stop") {
            if let Some(exit) = ListenerSessionExit::read(&managed)? {
                status["session_exit"] = json!(exit);
            }
        }
        (status, observation.lock)
    } else {
        let lock = MailboxRecord::held_lock(&path)?;
        (json!({"owned": lock.is_some()}), lock)
    };
    if with_owner {
        status["owner"] = match lock {
            Some(lock) => {
                let managed = path.join("managed");
                let worker = match listener_worker::observe(&managed) {
                    Ok(worker) => {
                        if let Some(attachment) = worker.as_ref().and_then(|worker| {
                            listener_worker::observe_attachment(&managed, worker)
                                .ok()
                                .flatten()
                        }) {
                            status["instance_attachment"] = json!(attachment);
                        }
                        json!(worker)
                    }
                    Err(_) => json!({"state": "unavailable", "reason": "status_unavailable"}),
                };
                json!({
                    "binding": path.file_name().and_then(std::ffi::OsStr::to_str),
                    "lock": {
                        "device": lock.dev().to_string(),
                        "inode": lock.ino().to_string(),
                    },
                    "worker": worker,
                })
            }
            None => Value::Null,
        };
        if let Ok(Some(gap)) = ListenerSupervisorGap::observe(&path) {
            status["supervisor_gap"] = json!(gap);
        }
    }
    if with_harness {
        append_harness_status(&path, &mut status);
    }
    Ok(format!("{status}\n"))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn append_harness_status(path: &std::path::Path, status: &mut Value) {
    let kimi = kimi_cli::status(path);
    let kimi_wake = native_status(kimi_managed_wake::status(path));
    let has_kimi_observer = !matches!(&kimi, Ok(None)) || kimi_wake.is_some();
    let mut harness = match kimi {
        Ok(Some(observation)) => observation,
        Ok(None) => json!({"state": "unknown", "reason": "unpaired"}),
        Err(_) => json!({"state": "unknown", "reason": "status_unavailable"}),
    };
    if has_kimi_observer {
        harness["observer"] = json!("kimi_code_cli");
    }
    if let Some(wake) = kimi_wake {
        harness["wake"] = wake;
    }
    status["harness"] = harness;
    for (field, observation) in [
        ("codex_wake", codex_wake::managed::status(path)),
        ("codex_policy", codex_wake::managed::policy::status(path)),
        ("claude_terminal", claude_terminal::status(path)),
        ("claude_wake", claude_wake::status(path)),
        ("pi_wake", pi_managed_wake::status(path)),
        ("dsh_wake", dsh_managed_wake::status(path)),
        (
            "dsh_terminal",
            dsh_managed_wake::frontend_events::status(path),
        ),
        (
            "dsh_refusal_delivery",
            dsh_managed_wake::refusal_delivery::status(path),
        ),
    ] {
        if let Some(observation) = native_status(observation) {
            status[field] = observation;
        }
    }
    let configured = status["harness"].get("wake").is_some()
        || ["codex_wake", "claude_wake", "pi_wake", "dsh_wake"]
            .into_iter()
            .any(|field| status.get(field).is_some());
    match automatic_wake_status(path, configured) {
        Ok(Some(observation)) => status["automatic_wake"] = json!(observation),
        Ok(None) => (),
        Err(_) => status["automatic_wake"] = json!("status_unavailable"),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn native_status(observation: Result<Option<Value>, CliError>) -> Option<Value> {
    observation
        .unwrap_or_else(|_| Some(json!({"state": "unavailable", "reason": "status_unavailable"})))
}

/// Record one native lifecycle callback for an explicitly paired Kimi Code role.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub async fn run_kimi_hook(
    cfg: &Config,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let Some(launch_id) = kimi_cli::launch_id()? else {
        return Ok(String::new());
    };
    let state = load_state(cfg)?;
    let (api, role) = role_mailbox(cfg, &state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let Some(session) = kimi_cli::record_hook(&path, &launch_id)? else {
        return Ok(String::new());
    };
    if !kimi_managed_wake::owns_terminal_launch(&path, &launch_id)? {
        return Ok(String::new());
    }
    let native = ListenerNativeSession::new(HostWakeHarness::Kimi, session)?;
    if let Some(exit) = ListenerSessionExit::for_native(&path.join("managed"), &native)? {
        run_listener_start_when(
            cfg,
            &state,
            selected_role,
            explicit_server,
            ListenerStartCondition::AfterSessionExit(exit),
        )
        .await?;
    }
    Ok(String::new())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Serialize)]
struct ListenerStatus {
    owned: bool,
    managed: bool,
    stream: Option<ListenerStreamState>,
    #[serde(skip)]
    lock: Option<std::fs::Metadata>,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn listener_status(path: &std::path::Path) -> Result<ListenerStatus, CliError> {
    use state_store::MailboxRecord;

    let lock = MailboxRecord::held_lock(path)?;
    let owned = lock.is_some();
    let registration = path.join("managed");
    let managed = owned && MailboxRecord::is_owned(&registration)?;
    let stream = registration.join("stream");
    let stream = if managed && MailboxRecord::is_owned(&stream)? {
        MailboxRecord::read_current(&stream)?
            .as_deref()
            .map(serde_json::from_slice::<ListenerStreamState>)
            .transpose()
            .map_err(|_| CliError::state("Invalid managed listener stream state.".into()))?
    } else {
        None
    };
    let (lock, managed, stream) = if managed && !MailboxRecord::is_owned(&registration)? {
        (MailboxRecord::held_lock(path)?, false, None)
    } else {
        (lock, managed, stream)
    };
    Ok(ListenerStatus {
        owned: lock.is_some(),
        managed,
        stream,
        lock,
    })
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn claim_listener(
    path: &std::path::Path,
    supervised: bool,
) -> Result<state_store::MailboxRecord, CliError> {
    let ownership = state_store::MailboxRecord::open(path).map_err(|error| {
        CliError::state(format!(
            "Could not acquire mailbox listener ownership: {error}"
        ))
    })?;
    if !supervised && state_store::MailboxRecord::is_owned(&path.join("supervisor"))? {
        return Err(CliError::state(
            "Could not acquire mailbox listener ownership: a supervisor owns this binding.".into(),
        ));
    }
    Ok(ownership)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn listener_should_run(control: Option<Vec<u8>>) -> Result<bool, CliError> {
    match control.as_deref() {
        Some(b"running") => Ok(true),
        Some(b"stop") => Ok(false),
        _ => Err(CliError::state(
            "Managed mailbox listener control record is invalid.".into(),
        )),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum WakeReconcileStatus {
    ProfileRequired,
    Verifying,
    IdentityUnavailable,
    ProfileUnavailable,
    InstallationPending,
    Installed,
    Preserved,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
const WAKE_PROFILE_MISSING: &str = "managed/wake-profile-needed";

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn automatic_wake_status(
    path: &std::path::Path,
    configured: bool,
) -> Result<Option<WakeReconcileStatus>, CliError> {
    use state_store::MailboxRecord;

    let managed = path.join("managed");
    if !MailboxRecord::is_owned(&managed)? {
        return Ok(None);
    }
    if let Some(report) = MailboxRecord::reader(&managed.join("wake-reconcile"))? {
        if report.is_owned()? {
            return report
                .read_current()?
                .as_deref()
                .map(serde_json::from_slice)
                .transpose()
                .map_err(|_| CliError::state("Invalid automatic wake status.".into()));
        }
    }
    if !configured && MailboxRecord::is_owned(&path.join(WAKE_PROFILE_MISSING))? {
        return Ok(Some(WakeReconcileStatus::ProfileRequired));
    }
    Ok(None)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
async fn watch_host_wake_profile(
    cfg: &Config,
    api: &ApiClient,
    role: &PrincipalRef,
    saved: Option<&StoredPrincipal>,
    path: &std::path::Path,
    running: impl Fn() -> Result<bool, CliError>,
) {
    use WakeReconcileStatus::*;

    let Some(saved) = saved else {
        return std::future::pending().await;
    };
    let retry = Duration::from_secs(30);
    let mut report = None;
    let mut missing_profile = None;
    while running().unwrap_or(false) {
        let source = HostWakeSource::for_listener(path);
        if matches!(source, Ok(None)) {
            report = None;
            if missing_profile.is_none() {
                // A separate lease keeps the existing reconciliation record readable by older CLIs.
                missing_profile = state_store::MailboxRecord::open_with_observers(
                    &path.join(WAKE_PROFILE_MISSING),
                )
                .ok();
            }
            tokio::time::sleep(retry).await;
            continue;
        }
        drop(missing_profile.take());
        let (record, previous) = report.get_or_insert_with(|| {
            let record = state_store::MailboxRecord::open_with_observers(
                &path.join("managed/wake-reconcile"),
            )
            .ok();
            (record, None)
        });
        let first = previous.is_none();
        let mut publish = |status| {
            if *previous != Some(status) {
                if let Some(record) = record.as_ref() {
                    let _ = record.publish(json!(status).to_string().as_bytes());
                }
                *previous = Some(status);
            }
        };
        let status = if let Ok(Some(_)) = source {
            if first {
                publish(Verifying);
            }
            let enrollment = verified_mailbox_enrollment(api, role, saved).await;
            if !running().unwrap_or(false) {
                break;
            }
            match enrollment {
                Ok((tenant, name)) => {
                    match apply_host_wake_profile(cfg, api, role, path, tenant, &name) {
                        Ok(installation) if installation.installed => Installed,
                        Ok(_) => Preserved,
                        Err(HostWakeApplyError::Install(_)) => InstallationPending,
                        Err(HostWakeApplyError::Source(_)) => ProfileUnavailable,
                    }
                }
                Err(_) => IdentityUnavailable,
            }
        } else {
            ProfileUnavailable
        };
        publish(status);
        if matches!(status, Installed | Preserved) {
            break;
        }
        tokio::time::sleep(retry).await;
    }
    // Keep this run's status observable until the worker stops.
    std::future::pending::<()>().await;
    drop(missing_profile);
    drop(report);
}

/// Observe a saved role in the foreground with a local, role-scoped stop request.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub async fn run_managed_listener(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    activity: ActivityVerbosity,
    supervised_by: Option<&str>,
    output: &mut impl io::Write,
) -> Result<(), CliError> {
    use state_store::MailboxRecord;

    let name = mailbox_role_name(state, selected_role)?;
    let (api, role) = role_mailbox(cfg, state, Some(name), explicit_server)?;
    let saved = state
        .principals
        .get(name)
        .filter(|saved| saved.id == role.id && saved.kind == "role");
    let path = listener_path(cfg, &api, &role);
    let managed = path.join("managed");
    let supervisor_changed =
        || CliError::state("The mailbox worker's supervisor lease changed.".into());
    let supervisor = if let Some(generation) = supervised_by {
        let lease =
            MailboxRecord::reader(&path.join("supervisor"))?.ok_or_else(supervisor_changed)?;
        Some((lease, generation))
    } else {
        None
    };
    let supervisor_alive = || -> Result<bool, CliError> {
        match &supervisor {
            Some((lease, generation)) => {
                Ok(lease.is_owned()? && lease.read()?.as_deref() == Some(generation.as_bytes()))
            }
            None => Ok(true),
        }
    };
    let mut instance = instance_lifetime::InstanceObservation::Unconfirmed;
    if !supervisor_alive()? {
        return Err(supervisor_changed());
    }
    let _ownership = claim_listener(&path, supervised_by.is_some())?;
    let (_registration, worker, control, stream, mut activity_log, codex_outcome, codex_policy) = {
        // A stop and a new registration observe the same serialization lock.
        let record = MailboxRecord::open_with_observers(&managed.join("control"))?;
        if !supervisor_alive()? {
            return Err(supervisor_changed());
        }
        if supervisor.is_some() && !listener_should_run(record.load()?)? {
            return Ok(());
        }
        let stream = MailboxRecord::open(&managed.join("stream"))?;
        // Initialize this run's stream before publishing managed ownership.
        let initial_state = json!(ListenerStreamState::Connecting).to_string();
        stream.publish(initial_state.as_bytes())?;
        let activity_log = listener_activity::ActivityWriter::open(&managed.join("activity"))?;
        let codex_outcome = codex_wake::managed::open_outcome(&path)?;
        let codex_policy = codex_wake::managed::policy::open_outcome(&path).ok();
        let worker = listener_worker::publish(&managed, supervised_by)?;
        let registration = MailboxRecord::open_with_observers(&managed)?;
        ListenerSessionExit::clear(&managed)?;
        if supervisor.is_none() {
            record.publish(b"running")?;
        }
        (
            registration,
            worker,
            record.into_reader(),
            stream,
            activity_log,
            codex_outcome,
            codex_policy,
        )
    };

    let running = || Ok(supervisor_alive()? && listener_should_run(control.read_current()?)?);
    let stop = async {
        while running()? {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Ok(())
    };
    let (inbox, changes) = tokio::sync::watch::channel(false);
    let (confirmed, mut readiness) = tokio::sync::watch::channel(false);
    let lifetime = instance.watch_shutdown(&api, &role, |attachment| {
        if let Some(worker) = &worker {
            worker.record_attachment(attachment);
        }
        confirmed.send_replace(true);
    });
    let mut previous_state = ListenerStreamState::Connecting;
    let receive = listen_notices(&api, &role.id, Some(activity), true, output, |event| {
        let state = event.stream_state();
        if state != previous_state {
            stream.publish(json!(state).to_string().as_bytes())?;
            previous_state = state;
        }
        match event {
            ListenerActivity::Inbox {
                waiting, has_more, ..
            } => {
                inbox.send_replace(waiting > 0 || has_more);
            }
            ListenerActivity::Disconnected => {
                inbox.send_replace(false);
            }
            ListenerActivity::UnreadReminder { .. } => (),
        }
        activity_log.record(event)
    });
    let mut dsh = dsh_managed_wake::Supervisor::default();
    let mut kimi = kimi_acp::Supervisor::managed();
    let mut pi = pi_managed_wake::Supervisor::default();
    let recovery = async {
        // Keep listening while the identity endpoint is unavailable. The wake
        // consumers start with the latest inbox state once ownership is known.
        if readiness.wait_for(|ready| *ready).await.is_err() {
            return;
        }
        tokio::select! {
            () = claude_wake::watch(cfg, &api, &role, &path, changes.clone(), running) => (),
            () = kimi_managed_wake::watch(&mut kimi, cfg, &api, &role.id, &path, changes.clone(), running) => (),
            () = dsh.watch(cfg, &api, &role, &path, changes.clone(), running) => (),
            () = pi.watch(cfg, &api, &role, &path, changes.clone(), running) => (),
            () = codex_wake::managed::watch(&api, &role, &path, &codex_outcome, changes, running) => (),
        }
    };
    let result = tokio::select! {
        result = lifetime => result,
        result = stop => result,
        result = receive => result,
        () = watch_host_wake_profile(cfg, &api, &role, saved, &path, running) => Ok(()),
        () = codex_wake::managed::policy::watch(cfg, &api, &role, saved, &path, codex_policy, running) => Ok(()),
        () = recovery => Ok(()),
    };
    tokio::join!(dsh.stop(), kimi.stop(), pi.stop());
    result
}

/// Request the current managed listener or supervisor's exit without a process signal.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_stop(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    run_listener_stop_with_registration(cfg, state, selected_role, explicit_server, None)
}

/// Request exit, optionally requiring the selected role's exact live worker registration.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_stop_with_registration(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    registration: Option<uuid::Uuid>,
) -> Result<String, CliError> {
    request_listener_stop(
        cfg,
        state,
        selected_role,
        explicit_server,
        ListenerStop::Operator(registration),
    )
}

/// Stop the exact registered worker observed during a verified native session exit.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_session_exit(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    exit: ListenerSessionExit,
) -> Result<String, CliError> {
    request_listener_stop(
        cfg,
        state,
        selected_role,
        explicit_server,
        ListenerStop::Native(exit),
    )
}

/// Stop the exact supervisor observed without a registered worker.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run_listener_supervisor_exit(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    gap: ListenerSupervisorGap,
    native: ListenerNativeSession,
) -> Result<String, CliError> {
    request_listener_stop(
        cfg,
        state,
        selected_role,
        explicit_server,
        ListenerStop::SupervisorGap { gap, native },
    )
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
enum ListenerStop {
    Operator(Option<uuid::Uuid>),
    Native(ListenerSessionExit),
    SupervisorGap {
        gap: ListenerSupervisorGap,
        native: ListenerNativeSession,
    },
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn request_listener_stop(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    request: ListenerStop,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let stop_requested = stop_listener(&path, request)?;
    Ok(format!("{}\n", json!({"stop_requested": stop_requested})))
}

/// Stop the listener after its paired native owner confirms departure.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn stop_after_native_exit(
    path: &std::path::Path,
    native: ListenerNativeSession,
) -> Result<(), CliError> {
    let request = if let Some(worker) = listener_worker::observe(&path.join("managed"))? {
        let registration = uuid::Uuid::parse_str(worker.registration_id())
            .map_err(|_| CliError::state("Invalid managed listener registration.".into()))?;
        ListenerStop::Native(ListenerSessionExit {
            registration,
            native: Some(native),
        })
    } else if let Some(gap) = ListenerSupervisorGap::observe(path)? {
        ListenerStop::SupervisorGap { gap, native }
    } else {
        return Ok(());
    };
    stop_listener(path, request)?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn stop_listener(path: &std::path::Path, request: ListenerStop) -> Result<bool, CliError> {
    use state_store::MailboxRecord;

    let managed = path.join("managed");
    let supervisor = path.join("supervisor");
    let has_owner = || -> Result<bool, CliError> {
        Ok(MailboxRecord::is_owned(&supervisor)? || MailboxRecord::is_owned(&managed)?)
    };
    let exit = match &request {
        ListenerStop::Operator(_) => None,
        ListenerStop::Native(exit) => Some(exit.clone()),
        ListenerStop::SupervisorGap { gap, native } => Some(gap.session_exit(native.clone())),
    };
    let manual_stop = matches!(&request, ListenerStop::Operator(None));
    let stop_requested =
        if has_owner()? || (manual_stop && ListenerSessionExit::read(&managed)?.is_some()) {
            let control = MailboxRecord::open_with_observers(&managed.join("control"))?;
            // Both a replacement supervisor and a replacement worker need this lock to publish.
            let active = match &request {
                ListenerStop::Operator(Some(registration))
                | ListenerStop::Native(ListenerSessionExit { registration, .. }) => {
                    let expected = registration.to_string();
                    listener_worker::observe(&managed)?
                        .is_some_and(|worker| worker.registration_id() == expected)
                }
                ListenerStop::Operator(None) => has_owner()?,
                ListenerStop::SupervisorGap { gap, .. } => {
                    ListenerSupervisorGap::observe(path)?.as_ref() == Some(gap)
                }
            };
            if exit.is_none() && (manual_stop || active) {
                ListenerSessionExit::clear(&managed)?;
            }
            if active && control.load()?.as_deref() != Some(b"stop") {
                match &request {
                    ListenerStop::Operator(_) => (),
                    ListenerStop::Native(exit) => exit.publish(&managed)?,
                    ListenerStop::SupervisorGap { gap, native } => gap.publish(&managed, native)?,
                }
                // Until this publication, readers ignore the staged exit record.
                control.publish(b"stop")?;
            }
            active && (exit.is_none() || ListenerSessionExit::read(&managed)? == exit)
        } else {
            false
        };
    Ok(stop_requested)
}

/// Shared human-facing activity levels for mailbox listener consumers.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum ActivityVerbosity {
    Quiet,
    Normal,
    Verbose,
}

#[derive(Serialize)]
struct MailboxActivity {
    severity: &'static str,
    text: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum ListenerActivity {
    Inbox {
        ready: bool,
        waiting: usize,
        has_more: bool,
    },
    UnreadReminder {
        unopened_before: UtcTimestamp,
    },
    Disconnected,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum ListenerStreamState {
    Connecting,
    Ready,
    Reconnecting,
}

impl ListenerActivity {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn event_name(self) -> &'static str {
        match self {
            Self::Inbox { ready: true, .. } => "ready",
            Self::Inbox { ready: false, .. } => "mailbox_changed",
            Self::UnreadReminder { .. } => "unread_reminder",
            Self::Disconnected => "disconnected",
        }
    }

    fn stream_state(self) -> ListenerStreamState {
        match self {
            Self::Inbox { .. } | Self::UnreadReminder { .. } => ListenerStreamState::Ready,
            Self::Disconnected => ListenerStreamState::Reconnecting,
        }
    }

    fn presentation(self, level: ActivityVerbosity) -> Option<MailboxActivity> {
        match self {
            Self::Inbox {
                ready,
                waiting,
                has_more,
            } => level.inbox(ready, waiting, has_more),
            Self::UnreadReminder { unopened_before } => Some(MailboxActivity {
                severity: "info",
                text: match level {
                    ActivityVerbosity::Quiet => "ReasonBraid unread mail is waiting.".into(),
                    ActivityVerbosity::Normal => {
                        "ReasonBraid reminder. Older unread mail is waiting.".into()
                    }
                    ActivityVerbosity::Verbose => format!(
                        "ReasonBraid reminder. Mail received before {unopened_before} is still unread."
                    ),
                },
            }),
            Self::Disconnected => Some(MailboxActivity {
                severity: "warning",
                text: "ReasonBraid mailbox disconnected. Reconnecting.".into(),
            }),
        }
    }
}

impl ActivityVerbosity {
    fn inbox(self, ready: bool, waiting: usize, has_more: bool) -> Option<MailboxActivity> {
        let event = if ready {
            "ReasonBraid mailbox connected."
        } else {
            "ReasonBraid mailbox updated."
        };
        let text = match self {
            Self::Quiet if waiting == 0 => return None,
            Self::Quiet => "ReasonBraid mail is waiting.".into(),
            Self::Normal => {
                let more = if has_more { "+" } else { "" };
                format!("{event} {waiting}{more} waiting.")
            }
            Self::Verbose => {
                let pages = if has_more {
                    "More pages available."
                } else {
                    "No more pages."
                };
                format!("{event} {waiting} waiting on the first page. {pages}")
            }
        };
        Some(MailboxActivity {
            severity: "info",
            text,
        })
    }
}

/// Observe mailbox availability and waiting message IDs on a continuing stream.
pub async fn run_listen(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    activity: Option<ActivityVerbosity>,
    text_only: bool,
    output: &mut impl io::Write,
) -> Result<(), CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let _ownership = claim_listener(&listener_path(cfg, &api, &role), false)?;
    listen_notices(&api, &role.id, activity, text_only, output, |_| Ok(())).await
}

async fn listen_notices(
    api: &ApiClient,
    role: &str,
    activity: Option<ActivityVerbosity>,
    text_only: bool,
    output: &mut impl io::Write,
    mut observe_activity: impl FnMut(ListenerActivity) -> Result<(), CliError>,
) -> Result<(), CliError> {
    let mut stream = ListenerStreamState::Connecting;
    let activity = activity.or(text_only.then_some(ActivityVerbosity::Normal));
    events::receive_mail(api, role, events::SubscriptionMode::Continuous, |event| {
        use events::SubscriptionEvent;
        let (mut notice, event) = match event {
            SubscriptionEvent::Inbox {
                ready,
                messages,
                has_more,
            } => {
                let message_ids = messages
                    .iter()
                    .map(|message| {
                        message["message_id"].as_str().ok_or_else(|| {
                            CliError::Malformed("an inbox message has no message ID".into())
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    json!({
                        "event": if ready { "ready" } else { "mailbox_changed" },
                        "message_ids": message_ids,
                        "has_more": has_more,
                    }),
                    ListenerActivity::Inbox {
                        ready,
                        waiting: message_ids.len(),
                        has_more,
                    },
                )
            }
            SubscriptionEvent::Disconnected if stream == ListenerStreamState::Reconnecting => {
                return Ok(false)
            }
            SubscriptionEvent::UnreadReminder { unopened_before } => (
                json!({"event": "unread_reminder", "unopened_before": unopened_before}),
                ListenerActivity::UnreadReminder { unopened_before },
            ),
            SubscriptionEvent::Disconnected => (
                json!({"event": "disconnected"}),
                ListenerActivity::Disconnected,
            ),
        };
        observe_activity(event)?;
        stream = event.stream_state();
        let presentation = activity.and_then(|level| event.presentation(level));
        let written = if text_only {
            let Some(presentation) = presentation else {
                return Ok(false);
            };
            writeln!(output, "{}", presentation.text)
        } else {
            if let Some(presentation) = presentation {
                notice["activity"] = json!(presentation);
            }
            writeln!(output, "{notice}")
        };
        written.and_then(|_| output.flush()).map_err(|error| {
            CliError::state(format!("Could not write mailbox notices: {error}"))
        })?;
        Ok(false)
    })
    .await?;
    Ok(())
}

/// An explicit recipient action on a waiting message.
pub enum MessageAction {
    Open,
    Acknowledge { allow_unread: bool },
}

fn message_reference(raw: &str) -> Result<MailboxMessageRef, CliError> {
    let bad_id = || CliError::usage("Copy a message ID from rb mailbox inbox.".into());
    let message = MailboxMessageRef::new(raw).map_err(|_| bad_id())?;
    if matches!(message.as_str(), "." | "..") {
        return Err(bad_id());
    }
    Ok(message)
}

fn message_endpoint(
    api: &ApiClient,
    message: &MailboxMessageRef,
    operation: &str,
) -> Result<reqwest::Url, CliError> {
    let bad_server = || CliError::usage("The selected ReasonBraid server is invalid.".into());
    let mut endpoint = reqwest::Url::parse(&api.base).map_err(|_| bad_server())?;
    endpoint
        .path_segments_mut()
        .map_err(|()| bad_server())?
        .pop_if_empty()
        .extend(["v1", "messages", message.as_str(), operation]);
    Ok(endpoint)
}

/// Read one exact, retained acknowledged message under the saved recipient.
pub async fn run_read_acknowledged(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    message_id: &str,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let message = message_reference(message_id)?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let endpoint = message_endpoint(&api, &message, "read-acknowledged")?;
    let response = api
        .parse(
            api.http
                .post(endpoint)
                .header(crate::PRINCIPAL_HEADER, &role.id)
                .send()
                .await?,
        )
        .await?;
    let recovered = AcknowledgedInboxMessage::deserialize(&response)
        .map_err(|error| CliError::Malformed(format!("acknowledged message: {error}")))?;
    if recovered.message.message_id != message.as_str() {
        return Err(CliError::Malformed(
            "the acknowledged read returned a different message".into(),
        ));
    }
    if json_out {
        return or_json(&response, true);
    }
    let mut output = format!(
        "Acknowledged at {}\n",
        recovered.acknowledged_at.to_rfc3339()
    );
    write_inbox_message(&mut output, &recovered.message);
    Ok(output)
}

/// Record receipt or completion for a message under the existing role.
pub async fn run_message_action(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    message_id: &str,
    action: MessageAction,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let message = message_reference(message_id)?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let (operation, time_field) = match action {
        MessageAction::Open => ("open", "opened_at"),
        MessageAction::Acknowledge { .. } => ("ack", "acknowledged_at"),
    };
    let mut endpoint = message_endpoint(&api, &message, operation)?;
    if let MessageAction::Acknowledge { allow_unread: true } = action {
        endpoint
            .query_pairs_mut()
            .append_pair("allow_unread", "true");
    }
    let response = api
        .parse(
            api.http
                .post(endpoint)
                .header(crate::PRINCIPAL_HEADER, &role.id)
                .send()
                .await?,
        )
        .await?;

    let bad_reply = || CliError::Malformed(format!("invalid mailbox {operation} result"));
    if response["message_id"].as_str() != Some(message.as_str()) {
        return Err(bad_reply());
    }
    let at = response[time_field]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(bad_reply)?;
    let replayed = response["replayed"].as_bool().ok_or_else(bad_reply)?;
    let (verb, detail) = match action {
        MessageAction::Open => {
            let shared = response["read_receipt_shared"]
                .as_bool()
                .ok_or_else(bad_reply)?;
            let verb = if replayed { "Already opened" } else { "Opened" };
            let detail = if shared {
                " Read receipt shared."
            } else {
                " Opening time kept private."
            };
            (verb, detail)
        }
        MessageAction::Acknowledge { .. } => {
            if response["state"].as_str() != Some("acknowledged") {
                return Err(bad_reply());
            }
            let verb = if replayed {
                "Already acknowledged"
            } else {
                "Acknowledged"
            };
            (verb, "")
        }
    };
    if json_out {
        return or_json(&response, true);
    }
    Ok(format!(
        "{verb} {} at {}.{detail}\n",
        message.as_str().escape_debug(),
        at.escape_debug()
    ))
}

fn message_body(text: Option<&str>) -> Result<MailboxBody, CliError> {
    let text = if let Some(text) = text {
        text.to_owned()
    } else {
        let stdin = io::stdin();
        if stdin.is_terminal() {
            return Err(CliError::usage(
                "Supply the message text as an argument or on standard input.".into(),
            ));
        }
        let mut input = String::new();
        stdin
            .lock()
            .take((MAX_MAILBOX_BODY_BYTES + 1) as u64)
            .read_to_string(&mut input)
            .map_err(|_| CliError::usage("Supply UTF-8 message text on standard input.".into()))?;
        input
    };
    MailboxBody::new(text).map_err(|error| CliError::usage(error.to_string()))
}

fn check_send_key(key: &str) -> Result<(), CliError> {
    if key.is_empty() || key.len() > 255 || key.contains('\0') {
        return Err(CliError::usage(
            "Supply an idempotency key of 1 to 255 bytes.".into(),
        ));
    }
    Ok(())
}

fn new_send_key(explicit: Option<&str>) -> Result<String, CliError> {
    let key = explicit
        .map(str::to_owned)
        .unwrap_or_else(|| uuid::Uuid::now_v7().to_string());
    check_send_key(&key)?;
    Ok(key)
}

fn send_definitively_refused(error: &CliError) -> bool {
    matches!(error, CliError::Server { status, code, .. }
        if (400..500).contains(status) && *status != 408 && code != "unknown")
}

#[derive(Serialize)]
struct OutgoingMessage<'a> {
    recipient_role: &'a str,
    kind: &'a str,
    body: &'a MailboxBody,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<&'a MailboxMessageRef>,
    idempotency_key: &'a str,
}

async fn post_message(
    api: &ApiClient,
    role: &PrincipalRef,
    message: &OutgoingMessage<'_>,
) -> Result<(Value, bool), CliError> {
    let response = api
        .http
        .post(format!("{}/v1/messages", api.base))
        .header(crate::PRINCIPAL_HEADER, &role.id)
        .json(message)
        .send()
        .await?;
    let status = response.status();
    let receipt = api.parse(response).await?;
    let replayed = status == reqwest::StatusCode::OK && receipt["replayed"].as_bool() == Some(true);
    let reply_matches = match message.reply_to {
        Some(original) => receipt["reply_to"].as_str() == Some(original.as_str()),
        None => receipt.get("reply_to").is_some_and(Value::is_null),
    };
    if (status != reqwest::StatusCode::CREATED && !replayed)
        || !reply_matches
        || receipt["sender_id"].as_str() != Some(role.id.as_str())
        || receipt["recipient_role"].as_str() != Some(message.recipient_role)
        || receipt["kind"].as_str() != Some(message.kind)
        || !receipt["message_id"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
    {
        return Err(CliError::Malformed(
            "the message receipt did not match the request".into(),
        ));
    }
    Ok((receipt, replayed))
}

fn format_sent(
    receipt: &Value,
    replayed: bool,
    subject: &str,
    json: bool,
) -> Result<String, CliError> {
    if json {
        return or_json(receipt, true);
    }
    let id = receipt["message_id"].as_str().unwrap_or_default();
    let result = if replayed { "already sent" } else { "queued" };
    Ok(format!("{subject} {result} as {}.\n", id.escape_debug()))
}

#[derive(Deserialize, Serialize)]
struct DirectoryPeer {
    #[serde(skip_serializing)]
    role_id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    display_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    online: Option<bool>,
}

#[derive(Deserialize, Serialize)]
struct PeerDirectory {
    peers: Vec<DirectoryPeer>,
}

async fn peer_directory(api: &ApiClient, role_id: &str) -> Result<PeerDirectory, CliError> {
    let response = api.get("/v1/directory/mailbox-peers", role_id).await?;
    serde_json::from_value(response)
        .map_err(|error| CliError::Malformed(format!("peer directory: {error}")))
}

/// List the saved role's visible peers without changing their presence.
pub async fn run_peers(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let directory = peer_directory(&api, &role.id).await?;
    if json_out {
        return serde_json::to_string_pretty(&directory)
            .map_err(|error| CliError::Malformed(format!("peer directory: {error}")));
    }
    if directory.peers.is_empty() {
        return Ok("No visible mailbox peers.\n".into());
    }
    let mut output = String::new();
    for peer in directory.peers {
        let status = if peer.online == Some(true) {
            "online"
        } else {
            "announced"
        };
        let name = peer.name.escape_debug();
        match peer.display_label.filter(|label| label != &peer.name) {
            Some(label) => writeln!(output, "{status}\t{} ({name})", label.escape_debug()),
            None => writeln!(output, "{status}\t{name}"),
        }
        .expect("a String accepts writes");
    }
    Ok(output)
}

#[derive(Serialize)]
pub struct PeerAddressQuery<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u16>,
}

#[derive(Deserialize, Serialize)]
struct PeerAddress {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    display_label: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct PeerAddressPage {
    peers: Vec<PeerAddress>,
    next: Option<String>,
}

/// Browse or search mailbox addresses through the saved role and origin.
pub async fn run_peer_addresses(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    query: PeerAddressQuery<'_>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let response = api
        .http
        .get(format!("{}/v1/directory/mailbox-peers/addresses", api.base))
        .header(crate::PRINCIPAL_HEADER, &role.id)
        .query(&query)
        .send()
        .await?;
    let response = match api.parse(response).await {
        Err(CliError::Server {
            status: 404, code, ..
        }) if code == "unknown" => {
            return Err(CliError::usage(
                "Mailbox address search is unavailable on this server.".into(),
            ));
        }
        other => other?,
    };
    let page: PeerAddressPage = serde_json::from_value(response)
        .map_err(|error| CliError::Malformed(format!("peer addresses: {error}")))?;
    if json_out {
        return serde_json::to_string_pretty(&page)
            .map_err(|error| CliError::Malformed(format!("peer addresses: {error}")));
    }
    if page.peers.is_empty() {
        return Ok("No matching mailbox addresses.\n".into());
    }
    let mut output = String::new();
    for peer in page.peers {
        let name = display_address(&peer.name);
        match peer.display_label.filter(|label| label != &peer.name) {
            Some(label) => writeln!(output, "{name}\t{}", label.escape_debug()),
            None => writeln!(output, "{name}"),
        }
        .expect("a String accepts writes");
    }
    if let Some(next) = page.next {
        writeln!(output, "Next page cursor {}", display_address(&next))
            .expect("a String accepts writes");
    }
    Ok(output)
}

fn display_address(name: &str) -> String {
    if name.trim().is_empty() {
        format!("{name:?}")
    } else {
        name.escape_debug().to_string()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum PeerVisibilityState {
    Absent,
    Announced,
    Online,
}

impl fmt::Display for PeerVisibilityState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Absent => "absent",
            Self::Announced => "announced",
            Self::Online => "online",
        })
    }
}

#[derive(Deserialize, Serialize)]
struct PeerVisibilityTransition {
    from: PeerVisibilityState,
    to: PeerVisibilityState,
    reason: String,
    observed_at: UtcTimestamp,
}

#[derive(Deserialize, Serialize)]
struct PeerVisibility {
    state: PeerVisibilityState,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_transition: Option<PeerVisibilityTransition>,
}

#[derive(Deserialize)]
struct PeerVisibilityReply {
    visibility: PeerVisibility,
}

/// Explain the saved role's authorized visibility lookup for an exact name.
pub async fn run_peer_visibility(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    name: &str,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    if name.trim().is_empty() {
        return Err(CliError::usage("Supply an exact peer name.".into()));
    }
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let body = match lookup_named_peer(&api, &role.id, "visibility", name).await {
        Err(CliError::Server {
            status: 404, code, ..
        }) if code == "unknown" => {
            return Err(CliError::usage(
                "Peer visibility is unavailable on this server.".into(),
            ));
        }
        result => result?,
    };
    let reply: PeerVisibilityReply = serde_json::from_value(body)
        .map_err(|error| CliError::Malformed(format!("peer visibility: {error}")))?;
    let visibility = reply.visibility;
    if json_out {
        return serde_json::to_string_pretty(&visibility)
            .map_err(|error| CliError::Malformed(format!("peer visibility: {error}")));
    }
    let mut output = format!("{}\t{}\n", visibility.state, name.escape_debug());
    if let Some(change) = visibility.last_transition {
        let reason = change.reason.replace('_', " ");
        writeln!(
            output,
            "Last observed change was from {} to {} at {} ({}).",
            change.from,
            change.to,
            change.observed_at,
            reason.escape_debug(),
        )
        .expect("a String accepts writes");
    } else {
        output.push_str("No retained visibility transition.\n");
    }
    Ok(output)
}

#[derive(Deserialize)]
struct ResolvedPeer {
    role_id: AgentRoleId,
}

async fn resolve_mailbox_recipient(
    api: &ApiClient,
    sender: &PrincipalRef,
    input: &str,
) -> Result<AgentRoleId, CliError> {
    if let Ok(role) = input.parse::<AgentRoleId>() {
        return Ok(role);
    }
    resolve_mailbox_peer_name(api, sender, input).await
}

async fn resolve_mailbox_peer_name(
    api: &ApiClient,
    sender: &PrincipalRef,
    input: &str,
) -> Result<AgentRoleId, CliError> {
    if input.trim().is_empty() {
        return Err(CliError::usage("Supply a peer name or role ID.".into()));
    }
    match lookup_named_peer(api, &sender.id, "resolve", input).await {
        Ok(body) => return parse_peer_address(body),
        // Older servers return an untyped 404 for this route. Do not retry a
        // current server's typed lookup failure against the live directory.
        Err(CliError::Server {
            status: 404, code, ..
        }) if code == "unknown" => {}
        Err(error) => return Err(error),
    }
    let peers = peer_directory(api, &sender.id).await?;
    let mut matching = peers
        .peers
        .iter()
        .filter(|peer| peer.name == input || peer.display_label.as_deref() == Some(input));
    let peer = matching.next().ok_or_else(|| {
        CliError::usage(format!(
            "No visible peer named {}. Use their exact current name or their role ID, which also works offline.",
            input.escape_debug()
        ))
    })?;
    if matching.next().is_some() {
        return Err(CliError::usage(format!(
            "More than one peer matches {}. Use the intended peer's role ID.",
            input.escape_debug()
        )));
    }
    peer.role_id
        .parse()
        .map_err(|_| CliError::Malformed("the selected peer has an invalid role ID".into()))
}

fn parse_peer_address(body: Value) -> Result<AgentRoleId, CliError> {
    let peer: ResolvedPeer = serde_json::from_value(body)
        .map_err(|error| CliError::Malformed(format!("peer address: {error}")))?;
    Ok(peer.role_id)
}

async fn resolve_enrollment_name(
    api: &ApiClient,
    sender: &PrincipalRef,
    name: &str,
) -> Result<AgentRoleId, CliError> {
    if name.contains('\0') {
        return Err(CliError::usage(
            "An enrollment name cannot include a NUL character.".into(),
        ));
    }
    match lookup_named_peer(api, &sender.id, "addresses/resolve", name).await {
        Err(CliError::Server {
            status: 404, code, ..
        }) if code == "unknown" => Err(CliError::usage(
            "Enrollment-name addressing is unavailable on this server.".into(),
        )),
        other => parse_peer_address(other?),
    }
}

async fn lookup_named_peer(
    api: &ApiClient,
    role_id: &str,
    operation: &str,
    name: &str,
) -> Result<Value, CliError> {
    let response = api
        .http
        .get(format!(
            "{}/v1/directory/mailbox-peers/{operation}",
            api.base
        ))
        .header(crate::PRINCIPAL_HEADER, role_id)
        .query(&[("name", name)])
        .send()
        .await?;
    api.parse(response).await
}

/// A new message, addressed by an exact visible peer name or a known role ID.
pub struct SendInput<'a> {
    pub recipient: &'a str,
    pub text: Option<&'a str>,
    pub kind: &'a str,
    pub idempotency_key: Option<&'a str>,
}

/// Send a new message through the saved role and origin.
pub async fn run_send(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    input: SendInput<'_>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    run_send_addressed(
        cfg,
        state,
        selected_role,
        input,
        json_out,
        explicit_server,
        false,
    )
    .await
}

/// Send by an explicit enrollment name when the recipient came from the address roster.
pub async fn run_send_addressed(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    input: SendInput<'_>,
    json_out: bool,
    explicit_server: bool,
    enrollment_name: bool,
) -> Result<String, CliError> {
    let body = message_body(input.text)?;
    let key = new_send_key(input.idempotency_key)?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let recipient = if enrollment_name {
        resolve_enrollment_name(&api, &role, input.recipient).await?
    } else {
        resolve_mailbox_recipient(&api, &role, input.recipient).await?
    }
    .to_string();
    let message = OutgoingMessage {
        recipient_role: &recipient,
        kind: input.kind,
        body: &body,
        reply_to: None,
        idempotency_key: &key,
    };
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let response = if !enrollment_name
        && input.idempotency_key.is_some()
        && input.recipient.parse::<AgentRoleId>().is_ok()
    {
        send_retry::send_exact(&api, &role, &message, None).await
    } else {
        send_retry::send(cfg, &api, &role, &message).await
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let response = post_message(&api, &role, &message).await;
    let (receipt, replayed) = response?;
    format_sent(&receipt, replayed, "Message", json_out)
}

/// Send the fixed watcher notice from the explicitly configured host mailbox.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub async fn run_listener_send_reminder(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    sender_id: AgentRoleId,
    recipient: AgentRoleId,
    idempotency_key: &str,
) -> Result<String, CliError> {
    let alias = selected_role.ok_or_else(|| {
        CliError::usage("Select the configured host mailbox with --as ROLE_NAME.".into())
    })?;
    if !explicit_server {
        return Err(CliError::usage(
            "Supply the recipient's verified origin with --server or REASONBRAID_SERVER.".into(),
        ));
    }
    let (api, role) = verified_listener_role(cfg, state, Some(alias), true)?;
    if role.id != sender_id.to_string() || sender_id == recipient {
        return Err(CliError::usage(
            "The saved host role must match the configured sender and differ from the recipient."
                .into(),
        ));
    }
    check_send_key(idempotency_key)?;
    let recipient = recipient.to_string();
    let body = message_body(Some(concat!(
        "ReasonBraid could not verify the supervised mailbox watcher for this enrollment. ",
        "The host will recheck the watcher."
    )))?;
    let (receipt, _) = post_message(
        &api,
        &role,
        &OutgoingMessage {
            recipient_role: &recipient,
            kind: "other",
            body: &body,
            reply_to: None,
            idempotency_key,
        },
    )
    .await?;
    if receipt["message_id"]
        .as_str()
        .and_then(|id| MailboxMessageRef::new(id).ok())
        .is_none()
    {
        return Err(CliError::Malformed(
            "the message receipt has an invalid message ID".into(),
        ));
    }
    or_json(&receipt, true)
}

/// A broadcast to the saved role's eligible peers.
pub struct BroadcastInput<'a> {
    pub text: Option<&'a str>,
    pub idempotency_key: Option<&'a str>,
}

/// How much of a successful broadcast receipt to print.
pub enum BroadcastOutput {
    Text,
    SummaryJson,
    FullJson,
}

#[derive(Deserialize)]
struct BroadcastDelivery {
    #[serde(rename = "recipient_role")]
    _recipient_role: AgentRoleId,
    message_id: MailboxMessageRef,
}

#[derive(Deserialize)]
struct BroadcastResult {
    sender_id: String,
    deliveries: Vec<BroadcastDelivery>,
    refusals: BTreeMap<String, u64>,
}

/// Queue one ordinary broadcast or recover the original receipt.
pub async fn run_broadcast(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    input: BroadcastInput<'_>,
    output: BroadcastOutput,
    explicit_server: bool,
) -> Result<String, CliError> {
    let body = message_body(input.text)?;
    let key = new_send_key(input.idempotency_key)?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let result = async {
        let response = api
            .http
            .post(format!("{}/v1/messages/broadcast", api.base))
            .header(crate::PRINCIPAL_HEADER, &role.id)
            .json(&json!({"body":body,"idempotency_key":key}))
            .send()
            .await?;
        let status = response.status();
        let receipt = api.parse(response).await?;
        let replayed =
            status == reqwest::StatusCode::OK && receipt["replayed"].as_bool() == Some(true);
        let shape = BroadcastResult::deserialize(&receipt)
            .map_err(|error| CliError::Malformed(format!("broadcast receipt: {error}")))?;
        if (status != reqwest::StatusCode::CREATED && !replayed) || shape.sender_id != role.id {
            return Err(CliError::Malformed(
                "the broadcast receipt did not match the request".into(),
            ));
        }
        let refused = shape
            .refusals
            .values()
            .try_fold(0_u64, |total, count| total.checked_add(*count))
            .ok_or_else(|| {
                CliError::Malformed("broadcast refusal count exceeds its bound".into())
            })?;
        let queued = shape.deliveries.len();
        match output {
            BroadcastOutput::FullJson => return or_json(&receipt, true),
            BroadcastOutput::SummaryJson => {
                let message_ids: Vec<_> = shape
                    .deliveries
                    .iter()
                    .map(|delivery| &delivery.message_id)
                    .collect();
                return or_json(
                    &json!({"queued":queued,"message_ids":message_ids,
                            "refusals":shape.refusals,"replayed":replayed}),
                    true,
                );
            }
            BroadcastOutput::Text => {}
        }
        let peers = if queued == 1 { "peer" } else { "peers" };
        let verb = if replayed { "already queued" } else { "queued" };
        let mut output = format!("Broadcast {verb} for {queued} {peers}.\n");
        for delivery in shape.deliveries {
            writeln!(output, "{}", delivery.message_id.as_str().escape_debug())
                .expect("write to string");
        }
        if refused > 0 {
            writeln!(output, "Refused deliveries ({refused}).").expect("write to string");
        }
        Ok(output)
    }
    .await;
    result.map_err(|cause| {
        if send_definitively_refused(&cause) {
            return cause;
        }
        CliError::BroadcastUnconfirmed {
            cause: Box::new(cause),
            key,
        }
    })
}

/// Read or change whether the saved role receives ordinary peer broadcasts.
pub async fn run_broadcast_preferences(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    setting: Option<bool>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let url = format!("{}/v1/messages/broadcast/preferences", api.base);
    let request = match setting {
        Some(enabled) => api.http.put(url).json(&json!({"enabled":enabled})),
        None => api.http.get(url),
    };
    let receipt = api
        .parse(
            request
                .header(crate::PRINCIPAL_HEADER, &role.id)
                .send()
                .await?,
        )
        .await?;
    let enabled = receipt["enabled"]
        .as_bool()
        .ok_or_else(|| CliError::Malformed("the server returned no broadcast preference".into()))?;
    if setting.is_some_and(|expected| expected != enabled) {
        return Err(CliError::Malformed(
            "the saved broadcast preference did not match the request".into(),
        ));
    }
    if json_out {
        return or_json(&receipt, true);
    }
    let state = if enabled { "on" } else { "off" };
    Ok(format!("Incoming peer broadcasts are {state}.\n"))
}

/// A reply to an incoming message. An omitted body is read from standard input.
pub struct ReplyInput<'a> {
    pub message_id: &'a str,
    pub text: Option<&'a str>,
    pub idempotency_key: Option<&'a str>,
}

/// A report of checkpoint readiness in response to an operator's exact request.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub struct HandoffReadyInput<'a> {
    pub request_message: &'a str,
    pub operator: &'a AgentRoleId,
    pub revision: &'a str,
    pub resume_pointer: &'a std::path::Path,
    pub session_digest: &'a str,
}

/// Verify local checkpoint evidence and send it as a linked reply to the operator.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub async fn run_listener_handoff_ready(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    input: HandoffReadyInput<'_>,
) -> Result<String, CliError> {
    let original = message_reference(input.request_message)?;
    let (api, role) = verified_listener_role(cfg, state, selected_role, explicit_server)?;
    let recipient = resolve_reply_recipient(&api, &role, &original).await?;
    if &recipient != input.operator {
        return Err(CliError::state(
            "The original checkpoint request came from a different operator role.".into(),
        ));
    }
    let health = checkpoint_listener_health(
        cfg,
        &api,
        &role,
        input.revision,
        input.resume_pointer,
        input.session_digest,
    )?;
    let body = json!({
        "type": "reasonbraid.handoff.ready.v1",
        "mailbox_binding": health["binding"],
        "session_digest": input.session_digest,
        "checkpoint": health["handoff_checkpoint"],
    });
    let body = message_body(Some(&body.to_string()))?;
    let (receipt, replayed) =
        post_linked_reply(&api, &role, &original, &recipient, &body, None).await?;
    format_sent(&receipt, replayed, "Checkpoint readiness", true)
}

fn repeatable_reply_key(
    role: &str,
    message: &MailboxMessageRef,
    recipient: &str,
    body: &MailboxBody,
) -> String {
    // Wire identities and validated mail contain no NUL. Keep the key stable
    // across invocations, including a retry after the original is acknowledged.
    let mut hash = Sha256::new();
    for field in [role, message.as_str(), recipient, body.as_str()] {
        hash.update(field.as_bytes());
        hash.update([0]);
    }
    format!("rb-reply-v1-{:x}", hash.finalize())
}

/// Resolve the original sender and send a reply using the saved role and origin.
pub async fn run_reply(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    input: ReplyInput<'_>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let original = message_reference(input.message_id)?;
    let body = message_body(input.text)?;
    if let Some(key) = input.idempotency_key {
        check_send_key(key)?;
    }
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let recipient = resolve_reply_recipient(&api, &role, &original).await?;
    let (receipt, replayed) = post_linked_reply(
        &api,
        &role,
        &original,
        &recipient,
        &body,
        input.idempotency_key,
    )
    .await?;
    format_sent(&receipt, replayed, "Reply", json_out)
}

async fn resolve_reply_recipient(
    api: &ApiClient,
    role: &PrincipalRef,
    original: &MailboxMessageRef,
) -> Result<AgentRoleId, CliError> {
    let endpoint = message_endpoint(api, original, "reply-target")?;
    let target = api
        .parse(
            api.http
                .get(endpoint)
                .header(crate::PRINCIPAL_HEADER, &role.id)
                .send()
                .await?,
        )
        .await?;
    if target["message_id"].as_str() != Some(original.as_str()) {
        return Err(CliError::Malformed(
            "the reply target returned a different message".into(),
        ));
    }
    let sender = target["sender_id"]
        .as_str()
        .ok_or_else(|| CliError::Malformed("the reply target has no sender".into()))?;
    sender.parse::<AgentRoleId>().map_err(|_| CliError::usage(
        "Replies are delivered to enrolled agent mailboxes. The original sender has no agent mailbox.".into(),
    ))
}

async fn post_linked_reply(
    api: &ApiClient,
    role: &PrincipalRef,
    original: &MailboxMessageRef,
    recipient: &AgentRoleId,
    body: &MailboxBody,
    idempotency_key: Option<&str>,
) -> Result<(Value, bool), CliError> {
    let recipient = recipient.to_string();
    let key = idempotency_key
        .map(str::to_owned)
        .unwrap_or_else(|| repeatable_reply_key(&role.id, original, &recipient, body));
    let message = OutgoingMessage {
        recipient_role: &recipient,
        kind: "reply",
        body,
        reply_to: Some(original),
        idempotency_key: &key,
    };
    post_message(api, role, &message).await
}

fn format_inbox(response: serde_json::Value, json_out: bool) -> Result<String, CliError> {
    if json_out {
        return or_json(&response, true);
    }
    let page: InboxPage = serde_json::from_value(response)
        .map_err(|error| CliError::Malformed(format!("inbox page: {error}")))?;
    if page.messages.is_empty() {
        return Ok("No waiting messages.\n".into());
    }
    let mut output = String::new();
    for message in &page.messages {
        write_inbox_message(&mut output, message);
        output.push('\n');
    }
    append_cursor(&mut output, page.next);
    Ok(output)
}

fn write_inbox_message(output: &mut String, message: &InboxMessage) {
    writeln!(
        output,
        "{} from {} ({})",
        message.message_id.escape_debug(),
        message.sender_id.escape_debug(),
        message.kind.escape_debug(),
    )
    .expect("a String accepts writes");
    for line in message.body.lines() {
        writeln!(output, "  {}", line.escape_debug()).expect("a String accepts writes");
    }
}

fn append_cursor(output: &mut String, cursor: Option<String>) {
    if let Some(cursor) = cursor {
        writeln!(
            output,
            "For the next page, add --after {}.",
            cursor.escape_debug()
        )
        .expect("a String accepts writes");
    }
}

fn scope(tenant: &str, recipient: &str) -> Result<(TenantId, AgentRoleId), CliError> {
    Ok((
        tenant
            .parse()
            .map_err(|_| CliError::usage("--tenant requires a strict ten_ identifier".into()))?,
        recipient
            .parse()
            .map_err(|_| CliError::usage("--recipient requires an agent role".into()))?,
    ))
}

/// Strict wire data, not a locally admitted policy. Keep every limit explicit;
/// the server owns expiry parsing, domain bounds and current authority.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PolicyConfig {
    enabled: bool,
    total_dimensions: MailboxResources,
    per_attempt: MailboxResources,
    per_root: MailboxResources,
    max_reply_depth: u32,
    max_concurrent: NonZeroU32,
    expires_at: String,
}

/// Explicit configuration data; None means first creation, never a wildcard.
pub struct PolicyArgs<'a> {
    pub recipient: &'a str,
    pub expected_version: Option<i64>,
    pub config: &'a str,
    pub reason: &'a str,
}

/// Inspect selected DATA for CAS/recovery, under server-side administration.
pub async fn run_policy_inspect(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    recipient: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let (tenant, recipient) = scope(tenant, recipient)?;
    let response = ApiClient::for_base(&cfg.server_base)?
        .get_admin(
            &principal.id,
            &format!("/v1/admin/mailbox/policies/{recipient}"),
            &tenant.to_string(),
        )
        .await?;
    or_json(&response, json_out)
}

/// One bounded CAS request. Never infer limits, selected version or a retry.
pub async fn run_policy_configure(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    args: PolicyArgs<'_>,
    json_out: bool,
) -> Result<String, CliError> {
    let (tenant, recipient) = scope(tenant, args.recipient)?;
    if args.expected_version.is_some_and(|version| version <= 0) {
        return Err(CliError::usage(
            "--expected-version must be positive".into(),
        ));
    }
    // Deserialize the original JSON directly into strict structs. A generic
    // Value map would silently collapse duplicate keys before server validation.
    let config: PolicyConfig = serde_json::from_str(args.config)
        .map_err(|error| CliError::usage(format!("invalid --config JSON: {error}")))?;
    let response = ApiClient::for_base(&cfg.server_base)?
        .post_admin(
            &principal.id,
            "/v1/admin/mailbox/policies",
            json!({"tenant_id":tenant,"recipient_role":recipient,
                "expected_version":args.expected_version,"config":config,"reason":args.reason}),
        )
        .await?;
    or_json(&response, json_out)
}

/// The operator retains these exact values when reconciling an uncertain grant.
pub struct HandleGrantArgs<'a> {
    pub recipient: &'a str,
    pub request_id: &'a str,
    pub expires_at: &'a str,
    pub reason: &'a str,
}

/// Submit once; current root/tenant/parent authority is decided by the server.
pub async fn run_handle_grant(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    args: HandleGrantArgs<'_>,
    json_out: bool,
) -> Result<String, CliError> {
    if principal.kind != "human" {
        return Err(CliError::usage(
            "an additional Handle grant requires --as an enrolled human".into(),
        ));
    }
    let (tenant, recipient) = scope(tenant, args.recipient)?;
    let request: EventId = args
        .request_id
        .parse()
        .map_err(|_| CliError::usage("--request-id requires a strict evt_ identifier".into()))?;
    let response = ApiClient::for_base(&cfg.server_base)?
        .post_admin(
            &principal.id,
            "/v1/admin/mailbox/handle-grants",
            json!({"tenant_id":tenant,"recipient_role":recipient,"request_id":request,
                "requested_expires_at":args.expires_at,"reason":args.reason}),
        )
        .await?;
    or_json(&response, json_out)
}
