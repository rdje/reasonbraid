//! Start the exact host-owned Claude Code session for an eligible mailbox arrival.

use super::{
    claude_terminal::{profile, recovery_target, work_directory, AdmissionPhase},
    codex_wake, kimi_managed_wake, listener_path, resolve_mailbox_recipient, role_mailbox,
    wake::{first_unsettled_candidate, WakeGrantHold},
    wake_receipt::settled_receipts,
};
use crate::{
    bootstrap_state::canonical_server,
    state_store::{mailbox_workspace_root, read_mailbox_host_profile, MailboxRecord},
    ApiClient, CliError, Config, PrincipalRef, StateFile,
};
use reasonbraid_core::{MailboxMessageRef, TenantId, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::OpenOptions,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    process::{Child, Command},
    sync::watch,
};
use uuid::Uuid;

const CONFIG: &str = "claude-managed-wake";
const RECHECK: Duration = Duration::from_secs(2);
const MAX_GRANT_BYTES: u64 = 16 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    grant: PathBuf,
    role: String,
    role_id: String,
    session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first_launch: Option<FirstLaunch>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FirstLaunch {
    workspace: PathBuf,
    config_dir: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EnrollmentProfile {
    server: String,
    tenant_id: TenantId,
    role: String,
    grant: PathBuf,
    config_dir: PathBuf,
}

impl EnrollmentProfile {
    pub(super) fn into_native_session(self) -> Result<String, CliError> {
        let grant = require_grant(&self.grant)?;
        if grant.role != self.role {
            return Err(CliError::usage(
                "The Claude Code wake grant names a different enrollment.".into(),
            ));
        }
        Ok(grant.session)
    }

    pub(super) const ENVIRONMENT: &str = "REASONBRAID_CLAUDE_ONBOARDING_PROFILE";

    pub(super) fn from_path(
        path: &Path,
        server: &str,
        tenant: TenantId,
        role: &str,
    ) -> Result<Self, CliError> {
        let input: Self = serde_json::from_slice(&read_mailbox_host_profile(path)?)
            .map_err(|_| CliError::usage("Invalid host Claude Code onboarding profile.".into()))?;
        if canonical_server(&input.server)? != server
            || input.tenant_id != tenant
            || input.role != role
        {
            return Err(CliError::usage(
                "The host Claude Code onboarding profile identifies a different mailbox enrollment."
                    .into(),
            ));
        }
        Ok(input)
    }

    pub(super) fn install(
        self,
        cfg: &Config,
        api: &ApiClient,
        role: &PrincipalRef,
    ) -> Result<bool, CliError> {
        let path = listener_path(cfg, api, role);
        let _configuration = configuration_lock(&path)?;
        if Setup::read(&path)?.is_some() {
            return Ok(false);
        }
        let grant = require_grant(&self.grant)?;
        if grant.role != self.role || !canonical_session(&grant.session) {
            return Err(CliError::usage(
                "The Claude Code wake grant must name this enrollment and a canonical session UUID."
                    .into(),
            ));
        }
        let root = mailbox_workspace_root()?;
        let (_, workspace) = work_directory(&root)?;
        profile(&root, &self.config_dir)?;
        let first_launch = FirstLaunch {
            workspace,
            config_dir: self.config_dir,
        };
        if recovery_target(&path)?.is_some_and(|target| {
            target.session_id != grant.session
                || target.workspace != first_launch.workspace
                || target.config_dir != first_launch.config_dir
        }) {
            return Err(CliError::usage(
                "The host Claude Code onboarding profile differs from this role's native owner."
                    .into(),
            ));
        }
        publish_setup(&path, &role.id, self.grant, grant, Some(first_launch))?;
        Ok(true)
    }
}

fn canonical_session(session: &str) -> bool {
    Uuid::parse_str(session).is_ok_and(|id| id.to_string() == session)
}

pub(super) fn first_session(
    path: &Path,
    role: &str,
    workspace: &Path,
    config_dir: &Path,
) -> Result<Option<String>, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(None);
    };
    let Some(first) = setup.first_launch else {
        return Ok(None);
    };
    if setup.role_id != role
        || first.workspace != workspace
        || first.config_dir != config_dir
        || !canonical_session(&setup.session_id)
    {
        return Err(CliError::usage(
            "Use the Claude Code work directory and configuration bound during enrollment.".into(),
        ));
    }
    Ok(Some(setup.session_id))
}

#[derive(Deserialize, Serialize)]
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
        let invalid = || {
            CliError::usage("Supply a private Claude Code wake grant in this Git worktree.".into())
        };
        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|part| !matches!(part, Component::Normal(name) if name != ".git"))
        {
            return Err(invalid());
        }
        let root = mailbox_workspace_root()?;
        let full = root.join(path);
        let parent = full.parent().ok_or_else(invalid)?;
        let canonical = match parent.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(invalid()),
        };
        if canonical != parent
            || parent
                .ancestors()
                .take_while(|ancestor| *ancestor != root)
                .any(|ancestor| ancestor.join(".git").symlink_metadata().is_ok())
        {
            return Err(invalid());
        }
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(
                (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32,
            )
            .open(&full)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(invalid()),
        };
        let metadata = file.metadata().map_err(|_| invalid())?;
        if !metadata.is_file()
            || metadata.mode() & 0o077 != 0
            || metadata.uid() != rustix::process::geteuid().as_raw()
            || metadata.dev() != root.metadata().map_err(|_| invalid())?.dev()
        {
            return Err(invalid());
        }
        let mut bytes = Vec::new();
        file.take(MAX_GRANT_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid())?;
        if bytes.len() as u64 > MAX_GRANT_BYTES {
            return Err(invalid());
        }
        let grant: Self = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if grant.since >= grant.expires_at
            || grant.senders.is_empty()
            || grant.kinds.is_empty()
            || grant.senders.iter().any(|sender| sender.trim().is_empty())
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

    fn reserves(&self) -> bool {
        !self.paused && UtcTimestamp::now() < self.expires_at
    }

    fn active(&self) -> bool {
        self.hold_reason(UtcTimestamp::now()).is_none()
    }

    fn hold_reason(&self, now: UtcTimestamp) -> Option<WakeGrantHold> {
        WakeGrantHold::for_window(self.paused, self.since, self.expires_at, now)
    }
}

impl Setup {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        MailboxRecord::read_current(&path.join(CONFIG))?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid managed Claude Code wake setup.".into()))
            })
            .transpose()
    }

    fn grant(&self) -> Result<Option<Grant>, CliError> {
        let grant = Grant::read(&self.grant)?;
        Ok(grant.filter(|grant| grant.role == self.role && grant.session == self.session_id))
    }

    fn revision(&self, grant: &Grant) -> Result<String, CliError> {
        let data = serde_json::to_vec(&(self, grant)).map_err(|_| {
            CliError::state("Could not encode the managed Claude Code wake grant.".into())
        })?;
        Ok(format!("{:x}", Sha256::digest(data)))
    }
}

fn competing(path: &Path) -> Result<bool, CliError> {
    Ok(codex_wake::managed::reserves_binding(path)?
        || kimi_managed_wake::reserves_binding(path)?
        || super::pi_managed_wake::reserves_binding(path)?
        || super::dsh_managed_wake::reserves_binding(path)?)
}

pub(super) fn configuration_lock(path: &Path) -> Result<MailboxRecord, CliError> {
    MailboxRecord::open(&path.join("managed-wake-config"))
}

fn require_grant(path: &Path) -> Result<Grant, CliError> {
    Grant::read(path)?
        .ok_or_else(|| CliError::usage("The private Claude Code wake grant was not found.".into()))
}

pub(super) fn reserves_binding(path: &Path) -> Result<bool, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(false);
    };
    Ok(setup.grant()?.is_some_and(|grant| grant.reserves()))
}

/// Bind recovery to the same private grant consumed by the installed Claude Code mod.
pub fn configure(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    grant_path: &Path,
) -> Result<String, CliError> {
    let grant = require_grant(grant_path)?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let (grant_api, grant_role) = role_mailbox(cfg, state, Some(&grant.role), explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let _configuration = configuration_lock(&path)?;
    let exact = recovery_target(&path)?.is_some_and(|target| target.session_id == grant.session);
    if grant_role.id != role.id || grant_api.base != api.base || !exact {
        return Err(CliError::usage(
            "The Claude Code wake grant must match this saved role and its owned session.".into(),
        ));
    }
    publish_setup(&path, &role.id, grant_path.to_owned(), grant, None)?;
    Ok(json!({"status":"configured"}).to_string())
}

fn publish_setup(
    path: &Path,
    role_id: &str,
    grant_path: PathBuf,
    grant: Grant,
    first_launch: Option<FirstLaunch>,
) -> Result<(), CliError> {
    if grant.reserves() && competing(path)? {
        return Err(CliError::usage(
            "Pause the other managed wake grant before configuring this role for Claude Code."
                .into(),
        ));
    }
    let setup = Setup {
        grant: grant_path,
        role: grant.role,
        role_id: role_id.into(),
        session_id: grant.session,
        first_launch,
    };
    let data = serde_json::to_vec(&setup).map_err(|_| {
        CliError::state("Could not encode the managed Claude Code wake setup.".into())
    })?;
    MailboxRecord::open(&path.join(CONFIG))?.publish(&data)
}

pub(super) fn authorize_launch(
    path: &Path,
    role: &str,
    session: &str,
    revision: &str,
    phase: Option<AdmissionPhase>,
) -> Result<(), CliError> {
    let inactive = || {
        CliError::usage(
            "The managed Claude Code wake grant is inactive or its pairing changed.".into(),
        )
    };
    let setup = Setup::read(path)?.ok_or_else(inactive)?;
    let grant = setup.grant()?.ok_or_else(inactive)?;
    if setup.role_id != role
        || setup.session_id != session
        || phase != Some(AdmissionPhase::Idle)
        || competing(path)?
        || !grant.active()
        || setup.revision(&grant)? != revision
        || settled_receipts(path, ["claude", session])?.is_none()
    {
        return Err(inactive());
    }
    Ok(())
}

pub(super) fn matches_session(
    path: &Path,
    role_id: &str,
    session: &str,
) -> Result<Option<bool>, CliError> {
    Ok(Setup::read(path)?.map(|setup| setup.role_id == role_id && setup.session_id == session))
}

pub(super) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(None);
    };
    let target = recovery_target(path)?;
    let (state, hold_reason) = match setup.grant() {
        Ok(Some(grant)) => match grant.hold_reason(UtcTimestamp::now()) {
            Some(reason) => ("inactive", Some(reason)),
            None => match competing(path) {
                Ok(true) => ("inactive", Some(WakeGrantHold::CompetingGrant)),
                Ok(false) if target.is_none() && setup.first_launch.is_some() => {
                    ("awaiting_owner", None)
                }
                Ok(false) => ("configured", None),
                Err(_) => ("unavailable", Some(WakeGrantHold::BindingUnavailable)),
            },
        },
        Ok(None) => ("inactive", Some(WakeGrantHold::GrantUnavailable)),
        Err(_) => ("unavailable", Some(WakeGrantHold::GrantUnavailable)),
    };
    let admission = target
        .filter(|target| target.session_id == setup.session_id)
        .and_then(|target| target.admission);
    let mut observation = json!({"state": state, "admission": admission});
    if let Some(reason) = hold_reason {
        observation["hold_reason"] = json!(reason);
    }
    Ok(Some(observation))
}

async fn candidate(
    api: &ApiClient,
    role: &PrincipalRef,
    path: &Path,
    grant: &Grant,
) -> Result<Option<MailboxMessageRef>, CliError> {
    let Some(settled) = settled_receipts(path, ["claude", &grant.session])? else {
        return Ok(None);
    };
    let mut senders = HashSet::new();
    for sender in &grant.senders {
        senders.insert(
            resolve_mailbox_recipient(api, role, sender)
                .await?
                .to_string(),
        );
    }
    first_unsettled_candidate(api, &role.id, &senders, &grant.kinds, grant.since, &settled).await
}

pub(super) async fn watch(
    cfg: &Config,
    api: &ApiClient,
    role: &PrincipalRef,
    path: &Path,
    mut inbox: watch::Receiver<bool>,
    running: impl Fn() -> Result<bool, CliError>,
) {
    let root = mailbox_workspace_root().ok();
    let executable = std::env::current_exe().ok();
    let mut launched: Option<Child> = None;
    let mut last_attempt = None;
    loop {
        tokio::select! {
            change = inbox.changed() => {
                if change.is_err() { return; }
                last_attempt = None;
            },
            _ = tokio::time::sleep(RECHECK), if *inbox.borrow() || launched.is_some() => (),
        }
        if let Some(child) = &mut launched {
            if matches!(child.try_wait(), Ok(Some(_))) {
                launched = None;
            } else {
                continue;
            }
        }
        if !*inbox.borrow() {
            last_attempt = None;
            continue;
        }
        let (Some(root), Some(executable)) = (&root, &executable) else {
            continue;
        };
        let Ok(Some(setup)) = Setup::read(path) else {
            continue;
        };
        let Ok(Some(target)) = recovery_target(path) else {
            continue;
        };
        if !target.available
            || target.admission != Some(AdmissionPhase::Idle)
            || setup.session_id != target.session_id
            || setup.role_id != role.id
            || competing(path).unwrap_or(true)
        {
            continue;
        }
        let Ok(Some(grant)) = setup.grant() else {
            continue;
        };
        if !grant.active() {
            continue;
        }
        let Ok(Some(message)) = candidate(api, role, path, &grant).await else {
            continue;
        };
        if last_attempt.as_ref() == Some(&message)
            || !*inbox.borrow()
            || !running().unwrap_or(false)
        {
            continue;
        }
        let cwd = root.join(&target.workspace);
        if !cwd.canonicalize().is_ok_and(|canonical| canonical == cwd) {
            continue;
        }
        let Ok(revision) = setup.revision(&grant) else {
            continue;
        };
        // The detached owner rechecks its grant and holds the terminal lock.
        // A replaced listener must not close the native session's input.
        let child = Command::new(executable)
            .args([
                "mailbox",
                "listener",
                "claude-recover",
                "--managed-grant",
                &revision,
                "--as",
                &setup.role,
            ])
            .current_dir(cwd)
            .env("REASONBRAID_CLI_STATE", root.join(&cfg.state_dir))
            .env("REASONBRAID_SERVER", &api.base)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .kill_on_drop(false)
            .spawn();
        if let Ok(child) = child {
            last_attempt = Some(message);
            launched = Some(child);
        }
    }
}
