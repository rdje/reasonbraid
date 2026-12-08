//! Host enrollment for an exact private DSH supervisor.

use super::{
    claude_wake, codex_wake, kimi_managed_wake, listener_path, pi_managed_wake,
    wake_receipt::valid_session_name,
};
use crate::{
    bootstrap_state::canonical_server,
    state_store::{
        mailbox_workspace_root, read_mailbox_host_profile, read_optional_mailbox_host_profile,
        MailboxRecord,
    },
    ApiClient, CliError, Config, PrincipalRef,
};
use reasonbraid_core::{TenantId, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::Command,
};

const CONFIG: &str = "dsh-managed-wake";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EnrollmentProfile {
    server: String,
    tenant_id: TenantId,
    role: String,
    session: String,
    dsh_home: PathBuf,
    patch: PathBuf,
    grant: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Grant {
    role: String,
    session: String,
    senders: Vec<String>,
    kinds: Vec<String>,
    since: UtcTimestamp,
    expires_at: UtcTimestamp,
    #[serde(default)]
    paused: bool,
}

impl Grant {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        let Some(bytes) = read_optional_mailbox_host_profile(path)? else {
            return Ok(None);
        };
        let invalid = || CliError::usage("Invalid private DSH wake grant.".into());
        let grant: Self = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if grant.senders.is_empty()
            || grant.senders.iter().any(|sender| sender.trim().is_empty())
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
        Ok(Some(grant))
    }

    fn reserves_binding(&self, now: UtcTimestamp) -> bool {
        !self.paused && now < self.expires_at
    }

    fn active(&self, now: UtcTimestamp) -> bool {
        self.reserves_binding(now) && now >= self.since
    }
}

impl EnrollmentProfile {
    pub(super) fn from_host(
        server: &str,
        tenant: TenantId,
        role: &str,
    ) -> Result<Option<Self>, CliError> {
        let Some(path) = std::env::var_os("REASONBRAID_DSH_ONBOARDING_PROFILE") else {
            return Ok(None);
        };
        let profile: Self =
            serde_json::from_slice(&read_mailbox_host_profile(Path::new(&path))?)
                .map_err(|_| CliError::usage("Invalid host DSH onboarding profile.".into()))?;
        if canonical_server(&profile.server)? != server
            || profile.tenant_id != tenant
            || profile.role != role
        {
            return Err(CliError::usage(
                "The host DSH onboarding profile identifies a different mailbox enrollment.".into(),
            ));
        }
        if profile.session.len() > 256 || !valid_session_name(&profile.session) {
            return Err(CliError::usage("Supply an exact DSH session ID.".into()));
        }
        Ok(Some(profile))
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
        let root = mailbox_workspace_root()?;
        let directory = std::env::current_dir()
            .map_err(|_| CliError::state("Could not resolve the DSH work directory.".into()))?;
        let workspace = directory
            .strip_prefix(&root)
            .map_err(|_| CliError::usage("Run DSH from the authorized worktree.".into()))?
            .to_path_buf();
        validate_home(&root, &self.dsh_home)?;
        read_mailbox_host_profile(&self.patch)?;
        let setup = Setup {
            role: self.role,
            role_id: role.id.clone(),
            session: self.session,
            workspace,
            dsh_home: self.dsh_home,
            patch: self.patch,
            grant: self.grant,
        };
        let grant = setup.live_grant()?.ok_or_else(|| {
            CliError::usage("The DSH grant must match this enrollment and native session.".into())
        })?;
        if grant.reserves_binding(UtcTimestamp::now()) && competing(&path)? {
            return Err(CliError::usage(
                "Pause the other managed wake grant before configuring this role for DSH.".into(),
            ));
        }
        let bytes = serde_json::to_vec(&setup)
            .map_err(|_| CliError::state("Could not encode the managed DSH wake setup.".into()))?;
        MailboxRecord::open(&path.join(CONFIG))?.publish(&bytes)?;
        Ok(true)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    role: String,
    role_id: String,
    session: String,
    workspace: PathBuf,
    dsh_home: PathBuf,
    patch: PathBuf,
    grant: PathBuf,
}

impl Setup {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        MailboxRecord::read_current(&path.join(CONFIG))?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid managed DSH wake setup.".into()))
            })
            .transpose()
    }

    fn live_grant(&self) -> Result<Option<Grant>, CliError> {
        Ok(Grant::read(&self.grant)?
            .filter(|grant| grant.role == self.role && grant.session == self.session))
    }
}

fn validate_home(root: &Path, relative: &Path) -> Result<(), CliError> {
    let invalid = || CliError::usage("Use a private ignored DSH home in this Git worktree.".into());
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(name) if name != ".git"))
    {
        return Err(invalid());
    }
    let home = root.join(relative);
    if MailboxRecord::reader(&home)?.is_none() {
        return Err(invalid());
    }
    let metadata = home.symlink_metadata().map_err(|_| invalid())?;
    if metadata.mode() & 0o077 != 0
        || !metadata.is_dir()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.dev() != root.metadata().map_err(|_| invalid())?.dev()
    {
        return Err(invalid());
    }
    let mut git = Command::new("git");
    for (name, _) in
        std::env::vars_os().filter(|(name, _)| name.to_string_lossy().starts_with("GIT_"))
    {
        git.env_remove(name);
    }
    if !git
        .current_dir(root)
        .args(["check-ignore", "-q", "--"])
        .arg(relative)
        .status()
        .map_err(|_| invalid())?
        .success()
    {
        return Err(invalid());
    }
    Ok(())
}

fn competing(path: &Path) -> Result<bool, CliError> {
    Ok(codex_wake::managed::reserves_binding(path)?
        || claude_wake::reserves_binding(path)?
        || kimi_managed_wake::reserves_binding(path)?
        || pi_managed_wake::reserves_binding(path)?)
}

pub(super) fn reserves_binding(path: &Path) -> Result<bool, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(false);
    };
    Ok(setup
        .live_grant()?
        .is_some_and(|grant| grant.reserves_binding(UtcTimestamp::now())))
}

pub(super) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(None);
    };
    let state = match setup.live_grant() {
        Ok(Some(grant)) if grant.active(UtcTimestamp::now()) && !competing(path)? => "configured",
        Ok(_) => "inactive",
        Err(_) => "unavailable",
    };
    Ok(Some(json!({"state":state})))
}
