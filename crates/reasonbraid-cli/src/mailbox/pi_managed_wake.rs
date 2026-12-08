//! Bind a host-managed wake grant to the exact enrolled Pi session.

use super::{
    claude_wake, codex_wake, kimi_managed_wake, listener_path, role_mailbox,
    wake_receipt::valid_session_name,
};
use crate::{
    bootstrap_state::canonical_server,
    state_store::{mailbox_workspace_root, read_optional_mailbox_host_profile, MailboxRecord},
    ApiClient, CliError, Config, PrincipalRef, StateFile,
};
use reasonbraid_core::{AgentRoleId, TenantId, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const CONFIG: &str = "pi-managed-wake";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    server: String,
    tenant_id: TenantId,
    role: String,
    grant: Grant,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Grant {
    session: String,
    senders: Vec<AgentRoleId>,
    kinds: Vec<String>,
    since: UtcTimestamp,
    expires_at: UtcTimestamp,
    #[serde(default)]
    paused: bool,
}

impl Grant {
    fn reserves_binding(&self, now: UtcTimestamp) -> bool {
        !self.paused && now < self.expires_at
    }

    fn active(&self, now: UtcTimestamp) -> bool {
        self.reserves_binding(now) && now >= self.since
    }
}

impl Profile {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        let Some(bytes) = read_optional_mailbox_host_profile(path)? else {
            return Ok(None);
        };
        let invalid = || CliError::usage("Invalid host Pi onboarding profile.".into());
        let mut profile: Self = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        profile.server = canonical_server(&profile.server)?;
        let grant = &profile.grant;
        if !valid_session_name(&grant.session)
            || grant.senders.is_empty()
            || grant.kinds.is_empty()
            || grant.since >= grant.expires_at
            || grant.kinds.iter().any(|kind| {
                !matches!(
                    kind.as_str(),
                    "question" | "bug_report" | "feature_request" | "reply" | "other"
                )
            })
        {
            return Err(invalid());
        }
        Ok(Some(profile))
    }
}

pub(super) struct EnrollmentProfile {
    source: PathBuf,
    profile: Profile,
}

impl EnrollmentProfile {
    pub(super) fn from_host(
        server: &str,
        tenant: TenantId,
        role: &str,
    ) -> Result<Option<Self>, CliError> {
        let Some(source) = std::env::var_os("REASONBRAID_PI_ONBOARDING_PROFILE").map(PathBuf::from)
        else {
            return Ok(None);
        };
        let profile = Profile::read(&source)?.ok_or_else(|| {
            CliError::usage("The private Pi onboarding profile was not found.".into())
        })?;
        if profile.server != server || profile.tenant_id != tenant || profile.role != role {
            return Err(CliError::usage(
                "The host Pi onboarding profile identifies a different mailbox enrollment.".into(),
            ));
        }
        Ok(Some(Self { source, profile }))
    }

    pub(super) fn install(
        self,
        cfg: &Config,
        api: &ApiClient,
        role: &PrincipalRef,
    ) -> Result<bool, CliError> {
        let path = listener_path(cfg, api, role);
        let _configuration = MailboxRecord::open(&path.join("managed-wake-config"))?;
        if Setup::read(&path)?.is_some() {
            return Ok(false);
        }
        if self.profile.grant.reserves_binding(UtcTimestamp::now()) && competing(&path)? {
            return Err(CliError::usage(
                "Pause the other managed wake grant before configuring this role for Pi.".into(),
            ));
        }
        let setup = Setup {
            source: self.source,
            workspace: current_workspace()?,
            server: self.profile.server,
            tenant_id: self.profile.tenant_id,
            role: self.profile.role,
            role_id: role.id.clone(),
            session: self.profile.grant.session,
        };
        let bytes = serde_json::to_vec(&setup)
            .map_err(|_| CliError::state("Could not encode the managed Pi wake setup.".into()))?;
        MailboxRecord::open(&path.join(CONFIG))?.publish(&bytes)?;
        Ok(true)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    source: PathBuf,
    workspace: PathBuf,
    server: String,
    tenant_id: TenantId,
    role: String,
    role_id: String,
    session: String,
}

impl Setup {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        MailboxRecord::read_current(&path.join(CONFIG))?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid managed Pi wake setup.".into()))
            })
            .transpose()
    }

    fn grant(&self) -> Result<Option<Grant>, CliError> {
        Ok(Profile::read(&self.source)?
            .filter(|profile| {
                profile.server == self.server
                    && profile.tenant_id == self.tenant_id
                    && profile.role == self.role
                    && profile.grant.session == self.session
            })
            .map(|profile| profile.grant))
    }
}

fn current_workspace() -> Result<PathBuf, CliError> {
    let root = mailbox_workspace_root()?;
    let directory = std::env::current_dir()
        .map_err(|_| CliError::state("Could not resolve the Pi work directory.".into()))?;
    directory
        .strip_prefix(root)
        .map(Path::to_owned)
        .map_err(|_| CliError::usage("Run Pi from the authorized worktree.".into()))
}

fn competing(path: &Path) -> Result<bool, CliError> {
    Ok(codex_wake::managed::reserves_binding(path)?
        || claude_wake::reserves_binding(path)?
        || kimi_managed_wake::reserves_binding(path)?
        || super::dsh_managed_wake::reserves_binding(path)?)
}

pub(super) fn reserves_binding(path: &Path) -> Result<bool, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(false);
    };
    Ok(setup
        .grant()?
        .is_some_and(|grant| grant.reserves_binding(UtcTimestamp::now())))
}

pub(super) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(None);
    };
    let state = match setup.grant() {
        Ok(Some(grant)) if grant.active(UtcTimestamp::now()) && !competing(path)? => "configured",
        Ok(_) => "inactive",
        Err(_) => "unavailable",
    };
    Ok(Some(json!({"state":state})))
}

/// Return an installed grant only to the exact Pi session in the saved work directory.
pub fn read_grant(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    session: &str,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let Some(setup) = Setup::read(&path)? else {
        return Ok("null".into());
    };
    if setup.role_id != role.id
        || role.tenant.as_deref().and_then(|value| value.parse().ok()) != Some(setup.tenant_id)
        || setup.server != api.base
        || setup.session != session
        || setup.workspace != current_workspace()?
        || competing(&path)?
    {
        return Ok("null".into());
    }
    let Some(grant) = setup
        .grant()?
        .filter(|grant| grant.active(UtcTimestamp::now()))
    else {
        return Ok("null".into());
    };
    Ok(json!({
        "role": setup.role,
        "session": grant.session,
        "senders": grant.senders,
        "kinds": grant.kinds,
        "since": grant.since,
        "expiresAt": grant.expires_at,
    })
    .to_string())
}
