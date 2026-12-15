//! Report native launcher observations from the current managed mailbox worker.

use super::listener_worker;
use crate::{state_store::MailboxRecord, CliError};
use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

#[derive(Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(super) enum LaunchState {
    ProcessStarted,
    PairingReady,
    NativeOwnerConfirmed,
    Exited { successful: bool },
    Failed { reason: LaunchFailure },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum LaunchFailure {
    InvalidInputs,
    ExecutableUnavailable,
    ProcessStart,
    InitializationWrite,
    ProcessObservation,
    ReadinessChannel,
    PairingUnconfirmed,
    NativeOwnerUnconfirmed,
}

impl LaunchFailure {
    pub(super) fn spawn(error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::NotFound => Self::ExecutableUnavailable,
            _ => Self::ProcessStart,
        }
    }
}

#[derive(Deserialize, Serialize)]
pub(super) struct Observation {
    at: UtcTimestamp,
    #[serde(flatten)]
    state: LaunchState,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    worker: String,
    launch: Observation,
}

pub(super) struct Reporter {
    writer: MailboxRecord,
    worker: String,
}

impl Reporter {
    pub(super) fn record(
        reporter: &mut Option<Self>,
        listener: &Path,
        name: &str,
        state: LaunchState,
    ) {
        if reporter.is_none() {
            *reporter = Self::open(listener, name).ok().flatten();
        }
        if let Some(reporter) = reporter {
            // A diagnostics failure must leave the mailbox worker usable.
            let _ = reporter.write(state);
        }
    }

    fn open(listener: &Path, name: &str) -> Result<Option<Self>, CliError> {
        let managed = listener.join("managed");
        let Some(worker) = listener_worker::observe(&managed)? else {
            return Ok(None);
        };
        let writer = MailboxRecord::open_with_observers(&managed.join(name))?;
        writer.publish(b"null")?;
        Ok(Some(Self {
            writer,
            worker: worker.registration_id().into(),
        }))
    }

    fn write(&self, state: LaunchState) -> Result<(), CliError> {
        let snapshot = Snapshot {
            worker: self.worker.clone(),
            launch: Observation {
                at: UtcTimestamp::now(),
                state,
            },
        };
        let bytes = serde_json::to_vec(&snapshot)
            .map_err(|_| CliError::state("Could not encode mailbox launcher health.".into()))?;
        self.writer.publish(&bytes)
    }
}

pub(super) fn observe(listener: &Path, name: &str) -> Result<Option<Observation>, CliError> {
    let managed = listener.join("managed");
    let Some(reader) = MailboxRecord::reader(&managed.join(name))? else {
        return Ok(None);
    };
    if !reader.is_owned()? {
        return Ok(None);
    }
    let Some(bytes) = reader.read_for_poll()? else {
        return Ok(None);
    };
    let snapshot: Option<Snapshot> = serde_json::from_slice(&bytes)
        .map_err(|_| CliError::state("Invalid mailbox launcher health.".into()))?;
    let Some(snapshot) = snapshot else {
        return Ok(None);
    };
    let current = listener_worker::observe(&managed)?
        .is_some_and(|worker| worker.registration_id() == snapshot.worker);
    Ok((current && reader.is_owned()?).then_some(snapshot.launch))
}
