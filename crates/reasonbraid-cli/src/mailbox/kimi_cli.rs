//! Project lifecycle callbacks from a paired Kimi Code terminal session.

use crate::{state_store::MailboxRecord, CliError};
use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const HOOK_LIMIT: u64 = 4 * 1024 * 1024;
const SIGNAL_TTL_MILLIS: i64 = 150_000;
const RECORD: &str = "kimi-cli-observation";
const LAUNCH_ENV: &str = "REASONBRAID_KIMI_LAUNCH_ID";

#[derive(Clone, Copy, Deserialize)]
enum Event {
    SessionStart,
    TurnStarted,
    Stop,
    StopFailure,
    Interrupt,
    SessionEnd,
    SessionHeartbeat,
}

#[derive(Deserialize)]
struct Hook {
    hook_event_name: Event,
    client_type: String,
    session_id: String,
    cwd: PathBuf,
    turn_id: Option<u64>,
    finish_reason: Option<String>,
    source: Option<String>,
    reason: Option<String>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Starting,
    Running,
    Idle,
    Failed,
    Interrupted,
    Closed,
}

#[derive(Deserialize, Serialize)]
struct Observation {
    state: State,
    observed_at: UtcTimestamp,
    turn_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<ObservationSource>,
}

#[derive(Deserialize, Serialize)]
struct TurnFailure {
    observed_at: UtcTimestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn_id: Option<u64>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ObservationSource {
    HostProcessExit,
}

#[derive(Deserialize, Serialize)]
struct TerminalSession {
    session_id: String,
    orderly_exit: bool,
}

#[derive(Deserialize, Serialize)]
struct Pairing {
    session_id: String,
    #[serde(default)]
    launch_id: Option<String>,
    observation: Option<Observation>,
    last_signal_at: Option<UtcTimestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_failure: Option<TurnFailure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    terminal_session: Option<TerminalSession>,
}

impl Pairing {
    fn new(session_id: &str, launch_id: String) -> Self {
        Self {
            session_id: session_id.into(),
            launch_id: Some(launch_id),
            observation: None,
            last_signal_at: None,
            last_failure: None,
            terminal_session: None,
        }
    }

    fn observe_terminal(&mut self, hook: &Hook) {
        match hook.hook_event_name {
            Event::SessionStart => {
                let qualified = matches!(hook.source.as_deref(), Some("startup" | "resume"))
                    && validate_session_id(&hook.session_id).is_ok();
                self.terminal_session = qualified.then(|| TerminalSession {
                    session_id: hook.session_id.clone(),
                    orderly_exit: false,
                });
            }
            Event::SessionEnd => {
                if let Some(session) = self.terminal_session.as_mut() {
                    session.orderly_exit = session.session_id == hook.session_id
                        && hook.reason.as_deref() == Some("exit");
                }
            }
            _ => {}
        }
    }

    fn apply(&mut self, hook: Hook, at: UtcTimestamp) {
        // Lifecycle callbacks may arrive after the next turn or the close
        // callback. Retain the failure independently of current readiness.
        if matches!(hook.hook_event_name, Event::StopFailure)
            && self
                .last_failure
                .as_ref()
                .and_then(|failure| failure.turn_id)
                .zip(hook.turn_id)
                .is_none_or(|(previous, incoming)| incoming > previous)
        {
            self.last_failure = Some(TurnFailure {
                observed_at: at,
                turn_id: hook.turn_id,
            });
        }
        let prior = self.observation.as_ref();
        let closed = prior.is_some_and(|prior| matches!(prior.state, State::Closed));
        if closed && !matches!(hook.hook_event_name, Event::SessionStart) {
            return;
        }
        let prior_turn = prior.and_then(|prior| prior.turn_id);
        if hook
            .turn_id
            .zip(prior_turn)
            .is_some_and(|(incoming, current)| incoming < current)
        {
            return;
        }
        self.last_signal_at = Some(at);
        let state = match hook.hook_event_name {
            Event::SessionStart if prior.is_none() || closed => State::Starting,
            Event::TurnStarted if hook.turn_id.is_some() && hook.turn_id != prior_turn => {
                State::Running
            }
            Event::Stop
                if hook.turn_id.is_some() && hook.finish_reason.as_deref() == Some("completed") =>
            {
                State::Idle
            }
            Event::Stop => State::Failed,
            Event::StopFailure => State::Failed,
            Event::Interrupt => State::Interrupted,
            Event::SessionEnd => State::Closed,
            _ => return,
        };
        let turn_id = if matches!(state, State::Starting) {
            None
        } else {
            hook.turn_id.or(prior_turn)
        };
        self.observation = Some(Observation {
            state,
            observed_at: at,
            turn_id,
            source: None,
        });
    }

    fn read(bytes: &[u8]) -> Result<Self, CliError> {
        serde_json::from_slice(bytes)
            .map_err(|_| CliError::state("Invalid local Kimi Code session observation.".into()))
    }

    fn publish(&self, record: &MailboxRecord) -> Result<(), CliError> {
        let bytes = serde_json::to_vec(self).map_err(|_| {
            CliError::state("Could not encode the Kimi Code session observation.".into())
        })?;
        record.publish(&bytes)
    }
}

pub(super) fn validate_session_id(session_id: &str) -> Result<(), CliError> {
    if session_id.is_empty()
        || session_id.len() > 200
        || !session_id.starts_with(|c: char| c.is_ascii_alphanumeric())
        || !session_id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        return Err(CliError::usage(
            "Supply an exact Kimi Code session ID.".into(),
        ));
    }
    Ok(())
}

pub(super) fn launch_id() -> Result<Option<String>, CliError> {
    std::env::var_os(LAUNCH_ENV)
        .map(|raw| {
            raw.to_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .filter(|id| !id.is_nil())
                .map(|id| id.to_string())
                .ok_or_else(|| {
                    CliError::usage(format!(
                        "{LAUNCH_ENV} must contain the host's Kimi launch UUID."
                    ))
                })
        })
        .transpose()
}

pub(super) fn pair(path: &Path, session_id: &str, launch_id: String) -> Result<(), CliError> {
    save_pairing(path, session_id, launch_id, false)
}

pub(super) fn pair_for_enrollment(
    path: &Path,
    session_id: &str,
    launch_id: String,
) -> Result<(), CliError> {
    save_pairing(path, session_id, launch_id, true)
}

fn save_pairing(
    path: &Path,
    session_id: &str,
    launch_id: String,
    preserve_existing: bool,
) -> Result<(), CliError> {
    let record = MailboxRecord::open_with_observers(&path.join(RECORD))?;
    if let Some(bytes) = record.load()? {
        let pairing = Pairing::read(&bytes)?;
        if pairing.session_id == session_id
            && pairing.launch_id.as_deref() == Some(launch_id.as_str())
        {
            return Ok(());
        }
        if preserve_existing {
            return Err(CliError::usage(
                "The host Kimi onboarding profile differs from this role's current lifecycle pairing."
                    .into(),
            ));
        }
    }
    Pairing::new(session_id, launch_id).publish(&record)
}

pub(super) fn rebind_terminal(
    path: &Path,
    session_id: &str,
    previous: &str,
    launch_id: &str,
) -> Result<(), CliError> {
    let changed = || CliError::state("The saved Kimi terminal pairing changed.".into());
    let record = MailboxRecord::open_with_observers(&path.join(RECORD))?;
    let pairing = Pairing::read(&record.load()?.ok_or_else(changed)?)?;
    if pairing.session_id != session_id || pairing.launch_id.as_deref() != Some(previous) {
        return Err(changed());
    }
    Pairing::new(session_id, launch_id.into()).publish(&record)
}

/// Record the hook and return the enrolled session ID on an exact native resume.
pub(super) fn record_hook(path: &Path, launch_id: &str) -> Result<Option<String>, CliError> {
    let invalid =
        || CliError::usage("Supply one Kimi Code lifecycle hook as JSON on standard input.".into());
    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Err(invalid());
    }
    let hook: Hook =
        serde_json::from_reader(stdin.lock().take(HOOK_LIMIT)).map_err(|_| invalid())?;
    let cwd = std::env::current_dir().map_err(|error| {
        CliError::state(format!(
            "Could not locate the Kimi hook's worktree: {error}"
        ))
    })?;
    if hook.client_type != "kimi_code_cli" || hook.cwd != cwd {
        return Ok(None);
    }
    let path = path.join(RECORD);
    if MailboxRecord::read(&path)?.is_none() {
        return Ok(None);
    }
    let record = MailboxRecord::open_with_observers(&path)?;
    let Some(bytes) = record.load()? else {
        return Ok(None);
    };
    let mut pairing = Pairing::read(&bytes)?;
    let paired = hook.session_id == pairing.session_id;
    let terminal_event = matches!(
        hook.hook_event_name,
        Event::SessionStart | Event::SessionEnd
    );
    if pairing.launch_id.as_deref() == Some(launch_id) && (paired || terminal_event) {
        let resumed = paired
            && matches!(hook.hook_event_name, Event::SessionStart)
            && hook.source.as_deref() == Some("resume");
        // A switch changes the launch's active context even when its new session is unpaired.
        pairing.observe_terminal(&hook);
        if paired {
            pairing.apply(hook, UtcTimestamp::now());
        }
        pairing.publish(&record)?;
        return Ok(resumed.then_some(pairing.session_id));
    }
    Ok(None)
}

pub(super) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(bytes) = MailboxRecord::read(&path.join(RECORD))? else {
        return Ok(None);
    };
    let pairing = Pairing::read(&bytes)?;
    let unknown =
        |reason| Some(json!({"kind": "kimi_code_cli", "state": "unknown", "reason": reason}));
    if pairing.launch_id.is_none() {
        return Ok(unknown("launch_unbound"));
    }
    let (Some(observed), Some(signal)) = (pairing.observation, pairing.last_signal_at) else {
        return Ok(unknown("awaiting_hook"));
    };
    let age = UtcTimestamp::now().unix_millis() - signal.unix_millis();
    let mut status =
        if !matches!(observed.state, State::Closed) && !(0..=SIGNAL_TTL_MILLIS).contains(&age) {
            json!({
                "kind": "kimi_code_cli", "state": "unknown", "reason": "stale",
                "last_signal_at": signal,
            })
        } else {
            let mut current = json!({
                "kind": "kimi_code_cli",
                "state": observed.state,
                "observed_at": observed.observed_at,
                "last_signal_at": signal,
            });
            if let Some(source) = observed.source {
                current["source"] = json!(source);
            }
            current
        };
    if let Some(failure) = pairing.last_failure {
        let mut observation = json!(failure);
        observation["source"] = json!("StopFailure");
        status["last_failure"] = observation;
    }
    Ok(Some(status))
}

pub(super) fn is_paired_session(path: &Path, session: &str) -> Result<bool, CliError> {
    Ok(paired_launch(path, session)?.is_some())
}

fn paired_session(path: &Path, session: &str) -> Result<Option<Pairing>, CliError> {
    let Some(bytes) = MailboxRecord::read(&path.join(RECORD))? else {
        return Ok(None);
    };
    let pairing = Pairing::read(&bytes)?;
    Ok((pairing.session_id == session).then_some(pairing))
}

pub(super) fn paired_launch(path: &Path, session: &str) -> Result<Option<String>, CliError> {
    Ok(paired_session(path, session)?.and_then(|pairing| pairing.launch_id))
}

pub(super) fn awaiting_first_signal(
    path: &Path,
    session: &str,
    launch_id: &str,
) -> Result<bool, CliError> {
    Ok(paired_session(path, session)?.is_some_and(|pairing| {
        pairing.launch_id.as_deref() == Some(launch_id) && pairing.last_signal_at.is_none()
    }))
}

pub(super) fn confirmed_terminal_exit(
    path: &Path,
    session: &str,
    launch_id: &str,
) -> Result<bool, CliError> {
    Ok(paired_session(path, session)?
        .filter(|pairing| pairing.launch_id.as_deref() == Some(launch_id))
        .and_then(|pairing| pairing.terminal_session)
        .is_some_and(|active| active.session_id == session && active.orderly_exit))
}

pub(super) fn record_process_exit(
    path: &Path,
    session: &str,
    launch_id: &str,
) -> Result<(), CliError> {
    let record = MailboxRecord::open_with_observers(&path.join(RECORD))?;
    let Some(bytes) = record.load()? else {
        return Ok(());
    };
    let mut pairing = Pairing::read(&bytes)?;
    if pairing.session_id != session || pairing.launch_id.as_deref() != Some(launch_id) {
        return Ok(());
    }
    if pairing
        .observation
        .as_ref()
        .is_some_and(|prior| matches!(prior.state, State::Closed))
    {
        return Ok(());
    }
    let at = UtcTimestamp::now();
    pairing.last_signal_at = Some(at);
    pairing.observation = Some(Observation {
        state: State::Closed,
        observed_at: at,
        turn_id: pairing.observation.and_then(|prior| prior.turn_id),
        source: Some(ObservationSource::HostProcessExit),
    });
    pairing.publish(&record)
}

pub(super) fn closed_at(
    path: &Path,
    session: &str,
    launch_id: &str,
) -> Result<Option<UtcTimestamp>, CliError> {
    let closed = paired_session(path, session)?
        .filter(|pairing| pairing.launch_id.as_deref() == Some(launch_id))
        .and_then(|pairing| pairing.observation)
        .filter(|observation| matches!(observation.state, State::Closed));
    Ok(closed.map(|observation| observation.observed_at))
}
