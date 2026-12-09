//! Bind retained listener stops to the native session that departed.

use super::{kimi_cli, listener_worker, wake_receipt, HostWakeHarness};
use crate::{state_store::MailboxRecord, CliError};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::{fmt, path::Path, str::FromStr};
use uuid::Uuid;

const RECORD: &str = "session-exit";

/// The exact native session whose owner verified an exit or return.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ListenerNativeSession {
    harness: HostWakeHarness,
    session: String,
}

impl ListenerNativeSession {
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

/// The observed worker registration and, for new native observers, its session.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ListenerSessionExit {
    #[serde(with = "super::canonical_uuid")]
    pub registration: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native: Option<ListenerNativeSession>,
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
        Ok(listener_worker::last_registered(managed)?
            .is_some_and(|worker| worker.registration_id() == expected)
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
        let bytes = if self.native.is_some() {
            serde_json::to_vec(self).map_err(|_| {
                CliError::state("Could not encode the managed listener session exit.".into())
            })?
        } else {
            self.registration.to_string().into_bytes()
        };
        MailboxRecord::open(&managed.join(RECORD))?.publish(&bytes)
    }

    pub(super) fn clear(managed: &Path) -> Result<(), CliError> {
        let path = managed.join(RECORD);
        if MailboxRecord::read_current(&path)?.is_some_and(|bytes| !bytes.is_empty()) {
            MailboxRecord::open(&path)?.publish(b"")?;
        }
        Ok(())
    }
}
