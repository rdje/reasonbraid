//! Bind a host-managed wake grant to the exact enrolled Pi session.

mod recovery;
mod relocation;
mod rpc_recovery;

pub use relocation::{adopt as adopt_relocation, prepare as prepare_relocation};
pub(super) use rpc_recovery::Supervisor;

use super::{
    claude_wake, codex_wake, kimi_managed_wake, listener_path, role_mailbox,
    terminal_process::ChildIdentity, wake::WakeGrantHold, wake_launcher_health,
    wake_receipt::valid_session_name,
};
use crate::{
    bootstrap_state::canonical_server,
    state_store::{mailbox_workspace_root, read_optional_mailbox_host_profile, MailboxRecord},
    ApiClient, CliError, Config, PrincipalRef, StateFile,
};
use reasonbraid_core::{AgentRoleId, TenantId, UtcTimestamp};
use recovery::Recovery;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
};

const CONFIG: &str = "pi-managed-wake";
const HEALTH: &str = "pi-launcher";
const LAST_OWNER: &str = "last-owner";
const LAST_INTERRUPTION: &str = "pi-terminal-interruption";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum InterruptionKind {
    Error,
    Aborted,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Interruption {
    session: String,
    outcome: InterruptionKind,
    observed_at: UtcTimestamp,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    server: String,
    tenant_id: TenantId,
    role: String,
    grant: Grant,
    recovery: Option<Recovery>,
}

#[derive(Deserialize, PartialEq, Serialize)]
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
        self.hold_reason(now).is_none()
    }

    fn hold_reason(&self, now: UtcTimestamp) -> Option<WakeGrantHold> {
        WakeGrantHold::for_window(self.paused, self.since, self.expires_at, now)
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
    pub(super) fn into_native_session(self) -> String {
        self.profile.grant.session
    }

    pub(super) const ENVIRONMENT: &str = "REASONBRAID_PI_ONBOARDING_PROFILE";

    pub(super) fn from_path(
        source: &Path,
        server: &str,
        tenant: TenantId,
        role: &str,
    ) -> Result<Self, CliError> {
        let profile = Profile::read(source)?.ok_or_else(|| {
            CliError::usage("The private Pi onboarding profile was not found.".into())
        })?;
        if profile.server != server || profile.tenant_id != tenant || profile.role != role {
            return Err(CliError::usage(
                "The host Pi onboarding profile identifies a different mailbox enrollment.".into(),
            ));
        }
        Ok(Self {
            source: source.to_owned(),
            profile,
        })
    }

    pub(super) fn install(
        self,
        cfg: &Config,
        api: &ApiClient,
        role: &PrincipalRef,
    ) -> Result<bool, CliError> {
        let path = listener_path(cfg, api, role);
        let _configuration = MailboxRecord::open(&path.join("managed-wake-config"))?;
        let reserves_binding = self.profile.grant.reserves_binding(UtcTimestamp::now());
        let setup = Setup {
            source: self.source,
            workspace: current_workspace()?,
            server: self.profile.server,
            tenant_id: self.profile.tenant_id,
            role: self.profile.role,
            role_id: role.id.clone(),
            session: self.profile.grant.session,
            recovery: self.profile.recovery,
        };
        if let Some(previous) = Setup::read(&path)? {
            if previous.recovery.is_some()
                || !previous.same_scope(&setup)
                || setup.recovery.is_none()
            {
                return Ok(false);
            }
        } else if reserves_binding && competing(&path)? {
            return Err(CliError::usage(
                "Pause the other managed wake grant before configuring this role for Pi.".into(),
            ));
        }
        if let Some(recovery) = &setup.recovery {
            recovery.verify(&setup.workspace, &setup.session)?;
        }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery: Option<Recovery>,
}

impl Setup {
    fn same_scope(&self, other: &Self) -> bool {
        self.source == other.source
            && self.workspace == other.workspace
            && self.server == other.server
            && self.tenant_id == other.tenant_id
            && self.role == other.role
            && self.role_id == other.role_id
            && self.session == other.session
    }

    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        MailboxRecord::read_current(&path.join(CONFIG))?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid managed Pi wake setup.".into()))
            })
            .transpose()
    }

    fn matches_session(
        &self,
        api: &ApiClient,
        role: &PrincipalRef,
        session: &str,
    ) -> Result<bool, CliError> {
        Ok(self.matches_binding(api, role)
            && self.session == session
            && self.workspace == current_workspace()?)
    }

    fn matches_binding(&self, api: &ApiClient, role: &PrincipalRef) -> bool {
        self.role_id == role.id
            && role.tenant.as_deref().and_then(|value| value.parse().ok()) == Some(self.tenant_id)
            && self.server == api.base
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

pub(super) fn matches_session(
    path: &Path,
    api: &ApiClient,
    role: &PrincipalRef,
    session: &str,
) -> Result<Option<bool>, CliError> {
    Ok(
        Setup::read(path)?
            .map(|setup| setup.matches_binding(api, role) && setup.session == session),
    )
}

pub(super) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(None);
    };
    let (state, hold_reason) = match setup.grant() {
        Ok(Some(grant)) => match grant.hold_reason(UtcTimestamp::now()) {
            Some(reason) => ("inactive", Some(reason)),
            None => match competing(path) {
                Ok(true) => ("inactive", Some(WakeGrantHold::CompetingGrant)),
                Ok(false) => ("configured", None),
                Err(_) => ("unavailable", Some(WakeGrantHold::BindingUnavailable)),
            },
        },
        Ok(None) => ("inactive", Some(WakeGrantHold::GrantUnavailable)),
        Err(_) => ("unavailable", Some(WakeGrantHold::GrantUnavailable)),
    };
    let mut observation = json!({"state":state});
    if let Some(reason) = hold_reason {
        observation["hold_reason"] = json!(reason);
    }
    if let Some(recovery) = &setup.recovery {
        let retained = recovery
            .retained_phase(&setup.workspace, &setup.session)
            .unwrap_or("unavailable");
        observation["retained_phase"] = json!(retained);
    }
    if let Ok(Some(launch)) = wake_launcher_health::observe(path, HEALTH) {
        observation["launcher"] = json!(launch);
    }
    let interruption =
        MailboxRecord::read_current(&path.join(LAST_INTERRUPTION)).and_then(|bytes| {
            bytes
                .map(|bytes| {
                    serde_json::from_slice::<Interruption>(&bytes)
                        .map_err(|_| CliError::state("Invalid retained Pi interruption.".into()))
                })
                .transpose()
        });
    match interruption {
        Ok(Some(saved)) if saved.session == setup.session => {
            observation["last_interruption"] = json!({
                "outcome": saved.outcome, "observed_at": saved.observed_at, "source": "agent_settled",
            });
        }
        Err(_) => observation["last_interruption"] = json!({"state":"unavailable"}),
        Ok(_) => {}
    }
    Ok(Some(observation))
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
    if !setup.matches_session(&api, &role, session)? || competing(&path)? {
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

/// Hold a local Pi session lease while the owning process keeps its pipe open.
pub fn hold_owner(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    session: &str,
    session_file: &Path,
    owner_pid: u32,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let unconfigured = || format!("{}\n", json!({"state":"unconfigured"}));
    let Some(setup) = Setup::read(&path)? else {
        return Ok(unconfigured());
    };
    let Some(recovery) = &setup.recovery else {
        return Ok(unconfigured());
    };
    if !setup.matches_session(&api, &role, session)? {
        return Ok(unconfigured());
    }
    let owner_path = recovery.owner_path(session_file, &setup.session)?;
    recovery.verify(&setup.workspace, &setup.session)?;
    let identity = ChildIdentity::capture_parent(owner_pid)
        .ok_or_else(|| CliError::state("Could not verify the native Pi parent process.".into()))?;
    let busy = || format!("{}\n", json!({"state":"busy"}));
    let owner = match MailboxRecord::open(&owner_path) {
        Ok(owner) => owner,
        Err(_) if MailboxRecord::is_owned(&owner_path)? => return Ok(busy()),
        Err(error) => return Err(error),
    };
    if retained_owner(owner.load()?)?.is_some_and(|previous| !previous.relinquished_to(&identity)) {
        return Ok(busy());
    }
    let bytes = serde_json::to_vec(&identity)
        .map_err(|_| CliError::state("Could not encode the native Pi owner identity.".into()))?;
    // Retain the native process witness if only this helper is killed.
    owner.publish(&bytes)?;
    // Read the saved closure under the lease before Pi changes its native branch.
    let closed_entry = recovery
        .owned_close_entry(&setup.workspace, &setup.session)
        .unwrap_or_default();
    {
        let mut output = io::stdout().lock();
        writeln!(
            output,
            "{}",
            json!({
                "state": "held",
                "closed_entry": closed_entry,
                "role_id": role.id,
                "server": api.base,
            })
        )
        .and_then(|_| output.flush())
        .map_err(owner_pipe_error)?;
    }
    // Keep an exact witness after the lease is released, even between supervisor polls.
    let _ =
        MailboxRecord::open(&owner_path.join(LAST_OWNER)).and_then(|record| record.publish(&bytes));
    observe_owner_interruptions(io::stdin().lock(), &path, &setup.session)?;
    owner.publish(b"null")?;
    Ok(String::new())
}

fn observe_owner_interruptions(
    mut input: impl BufRead,
    path: &Path,
    session: &str,
) -> Result<(), CliError> {
    let mut frame = Vec::new();
    let mut discarding = false;
    while input
        .by_ref()
        .take(16)
        .read_until(b'\n', &mut frame)
        .map_err(owner_pipe_error)?
        != 0
    {
        let complete = frame.ends_with(b"\n");
        if !discarding && complete {
            let outcome = match frame.as_slice() {
                b"error\n" => Some(InterruptionKind::Error),
                b"aborted\n" => Some(InterruptionKind::Aborted),
                _ => None,
            };
            if let Some(outcome) = outcome {
                let interruption = Interruption {
                    session: session.into(),
                    outcome,
                    observed_at: UtcTimestamp::now(),
                };
                if let Err(error) = publish_interruption(path, &interruption) {
                    eprintln!("ReasonBraid could not retain the Pi interruption: {error}");
                }
            }
        }
        discarding = !complete;
        frame.clear();
    }
    Ok(())
}

fn publish_interruption(path: &Path, interruption: &Interruption) -> Result<(), CliError> {
    let bytes = serde_json::to_vec(interruption)
        .map_err(|_| CliError::state("Could not encode the native Pi interruption.".into()))?;
    MailboxRecord::open_with_observers(&path.join(LAST_INTERRUPTION))?.publish(&bytes)
}

fn retained_owner(bytes: Option<Vec<u8>>) -> Result<Option<ChildIdentity>, CliError> {
    match bytes {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|_| CliError::state("Invalid retained Pi owner identity.".into())),
        None => Ok(None),
    }
}

fn owner_pipe_error(error: io::Error) -> CliError {
    CliError::state(format!(
        "Could not communicate with the Pi session owner: {error}"
    ))
}
