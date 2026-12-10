//! Bind retained listener stops to the native session that departed.

use super::{kimi_cli, listener_worker, wake_receipt, HostWakeHarness};
use crate::{state_store::MailboxRecord, CliError};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::{fmt, path::Path, str::FromStr};
use uuid::Uuid;

const RECORD: &str = "session-exit";
const GAP_RECORD: &str = "session-exit-supervisor-gap";

/// The exact native session whose owner verified an exit or return.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ListenerNativeSession {
    harness: HostWakeHarness,
    session: String,
}

impl ListenerNativeSession {
    pub(super) fn harness(&self) -> HostWakeHarness {
        self.harness
    }

    pub(super) fn session(&self) -> &str {
        &self.session
    }

    pub(crate) fn new(harness: HostWakeHarness, session: String) -> Result<Self, CliError> {
        let native = Self { harness, session };
        if !native.valid() {
            return Err(CliError::usage(
                "Supply an exact native harness session ID.".into(),
            ));
        }
        Ok(native)
    }

    fn valid(&self) -> bool {
        let session = self.session.as_str();
        match self.harness {
            HostWakeHarness::Codex | HostWakeHarness::Claude => {
                Uuid::parse_str(session).is_ok_and(|id| id.to_string() == session)
            }
            HostWakeHarness::Kimi => kimi_cli::validate_session_id(session).is_ok(),
            HostWakeHarness::Pi | HostWakeHarness::Dsh => {
                session.len() <= 256 && wake_receipt::valid_session_name(session)
            }
        }
    }
}

impl fmt::Display for ListenerNativeSession {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let harness = self
            .harness
            .to_possible_value()
            .expect("host harness is a CLI value");
        write!(out, "{}:{}", harness.get_name(), self.session)
    }
}

impl FromStr for ListenerNativeSession {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (harness, session) = value.split_once(':').ok_or("Supply HARNESS:SESSION.")?;
        Self::new(HostWakeHarness::from_str(harness, false)?, session.into())
            .map_err(|error| error.to_string())
    }
}

/// A retained exit registration and the native session that departed, when known.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ListenerSessionExit {
    #[serde(with = "super::canonical_uuid")]
    pub registration: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native: Option<ListenerNativeSession>,
}

#[derive(Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ListenerStopObservation {
    Clear,
    RetainedStop,
    ExpectedSessionExit,
    DifferentSessionExit,
    UnscopedSessionExit,
    Unverified,
}

impl ListenerStopObservation {
    pub(super) fn observe(managed: &Path, expected: Option<&ListenerNativeSession>) -> Self {
        Self::read(managed, expected).unwrap_or(Self::Unverified)
    }

    fn read(managed: &Path, expected: Option<&ListenerNativeSession>) -> Result<Self, CliError> {
        let Some(control) = MailboxRecord::reader(&managed.join("control"))? else {
            return Ok(Self::Clear);
        };
        // Stop publication and worker registration share this control lock.
        if control.is_owned()? {
            return Ok(Self::Unverified);
        }
        let before = control.read_current()?;
        let observed = match before.as_deref() {
            None | Some(b"running") => Self::Clear,
            Some(b"stop") => match ListenerSessionExit::read(managed)? {
                None => Self::RetainedStop,
                Some(exit) => match (exit.native.as_ref(), expected) {
                    (Some(actual), Some(expected)) if actual == expected => {
                        Self::ExpectedSessionExit
                    }
                    (Some(_), Some(_)) => Self::DifferentSessionExit,
                    _ => Self::UnscopedSessionExit,
                },
            },
            Some(_) => Self::Unverified,
        };
        if control.is_owned()? || before != control.read_current()? {
            return Ok(Self::Unverified);
        }
        Ok(observed)
    }
}

/// A live supervisor generation observed between registered workers.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ListenerSupervisorGap {
    #[serde(with = "super::canonical_uuid")]
    pub generation: Uuid,
    #[serde(with = "super::canonical_uuid::optional")]
    pub last_worker_registration: Option<Uuid>,
}

impl ListenerSupervisorGap {
    pub(super) fn observe(path: &Path) -> Result<Option<Self>, CliError> {
        let Some(lease) = MailboxRecord::reader(&path.join("supervisor"))? else {
            return Ok(None);
        };
        let managed = path.join("managed");
        if !lease.is_owned()? || MailboxRecord::is_owned(&managed)? {
            return Ok(None);
        }
        let Some(snapshot) = lease.read_for_poll()? else {
            return Ok(None);
        };
        let last_worker_registration = last_worker_registration(&managed)?;
        if MailboxRecord::is_owned(&managed)?
            || !lease.is_owned()?
            || lease.read_for_poll()?.as_deref() != Some(snapshot.as_slice())
        {
            return Ok(None);
        }
        let generation = std::str::from_utf8(&snapshot)
            .ok()
            .and_then(registration_id);
        Ok(generation.map(|generation| Self {
            generation,
            last_worker_registration,
        }))
    }

    pub(super) fn session_exit(&self, native: ListenerNativeSession) -> ListenerSessionExit {
        ListenerSessionExit {
            registration: self.generation,
            native: Some(native),
        }
    }

    // The control lock must remain held from validation through publication.
    pub(super) fn publish(
        &self,
        managed: &Path,
        native: &ListenerNativeSession,
    ) -> Result<(), CliError> {
        // Keep the main stop record readable by workers from before gap support.
        publish_json(&managed.join(GAP_RECORD), self)?;
        self.session_exit(native.clone()).publish(managed)
    }
}

fn last_worker_registration(managed: &Path) -> Result<Option<Uuid>, CliError> {
    listener_worker::last_registered(managed)?
        .map(|worker| {
            registration_id(worker.registration_id())
                .ok_or_else(|| CliError::state("Invalid managed listener registration.".into()))
        })
        .transpose()
}

fn registration_id(value: &str) -> Option<Uuid> {
    Uuid::parse_str(value)
        .ok()
        .filter(|id| id.to_string() == value)
}

fn publish_json(path: &Path, record: &impl Serialize) -> Result<(), CliError> {
    let bytes = serde_json::to_vec(record).map_err(|_| {
        CliError::state("Could not encode the managed listener session exit.".into())
    })?;
    MailboxRecord::open(path)?.publish(&bytes)
}

impl ListenerSessionExit {
    pub(super) fn read(managed: &Path) -> Result<Option<Self>, CliError> {
        let Some(record) =
            MailboxRecord::read_current(&managed.join(RECORD))?.filter(|bytes| !bytes.is_empty())
        else {
            return Ok(None);
        };
        let legacy = std::str::from_utf8(&record)
            .ok()
            .and_then(|value| Uuid::parse_str(value).ok());
        let exit = if let Some(registration) = legacy {
            Self {
                registration,
                native: None,
            }
        } else {
            serde_json::from_slice::<Self>(&record)
                .ok()
                .filter(|exit| {
                    exit.native
                        .as_ref()
                        .is_some_and(ListenerNativeSession::valid)
                })
                .ok_or_else(|| CliError::state("Invalid managed listener session exit.".into()))?
        };
        let expected = exit.registration.to_string();
        if listener_worker::last_registered(managed)?
            .is_some_and(|worker| worker.registration_id() == expected)
        {
            return Ok(Some(exit));
        }
        if exit.native.is_none() {
            return Ok(None);
        }
        let Some(gap) = MailboxRecord::read_current(&managed.join(GAP_RECORD))?
            .filter(|bytes| !bytes.is_empty())
        else {
            return Ok(None);
        };
        let gap: ListenerSupervisorGap = serde_json::from_slice(&gap)
            .map_err(|_| CliError::state("Invalid managed listener supervisor gap.".into()))?;
        Ok((gap.generation == exit.registration
            && gap.last_worker_registration == last_worker_registration(managed)?)
        .then_some(exit))
    }

    pub(super) fn for_native(
        managed: &Path,
        native: &ListenerNativeSession,
    ) -> Result<Option<Self>, CliError> {
        Ok(Self::read(managed)?.filter(|exit| exit.native.as_ref() == Some(native)))
    }

    // Callers hold the managed control lock for each write.
    pub(super) fn publish(&self, managed: &Path) -> Result<(), CliError> {
        if self.native.is_some() {
            publish_json(&managed.join(RECORD), self)
        } else {
            MailboxRecord::open(&managed.join(RECORD))?
                .publish(self.registration.to_string().as_bytes())
        }
    }

    pub(super) fn clear(managed: &Path) -> Result<(), CliError> {
        for record in [RECORD, GAP_RECORD] {
            let path = managed.join(record);
            if MailboxRecord::read_current(&path)?.is_some_and(|bytes| !bytes.is_empty()) {
                MailboxRecord::open(&path)?.publish(b"")?;
            }
        }
        Ok(())
    }
}
