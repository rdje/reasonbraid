//! Read host-authorized native session intent independently of the installed pairing.

use super::{HostWakeSource, ListenerNativeSession};
use crate::{state_store, ApiClient, CliError, PrincipalRef};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

const RECORD: &str = "host-wake-source-authority";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Authority {
    source: HostWakeSource,
    canonical_role: String,
}

pub(super) fn remember(
    path: &Path,
    source: &HostWakeSource,
    canonical_role: &str,
) -> Result<(), CliError> {
    let bytes = serde_json::to_vec(&Authority {
        source: source.clone(),
        canonical_role: canonical_role.to_owned(),
    })
    .map_err(|_| CliError::state("Could not encode the host wake enrollment authority.".into()))?;
    let record = state_store::MailboxRecord::open_with_observers(&path.join(RECORD))?;
    if record.load()?.as_deref() != Some(bytes.as_slice()) {
        record.publish(&bytes)?;
    }
    Ok(())
}

#[derive(Eq, PartialEq)]
pub(super) enum Observation {
    Missing,
    Unavailable,
    Verified(ListenerNativeSession),
}

impl Observation {
    pub(super) fn session(&self) -> Option<&ListenerNativeSession> {
        match self {
            Self::Verified(session) => Some(session),
            _ => None,
        }
    }

    pub(super) fn report(&self) -> Value {
        match self {
            Self::Missing => json!({"state": "missing"}),
            Self::Unavailable => json!({"state": "unavailable"}),
            Self::Verified(session) => json!({
                "state": "verified",
                "session_digest": format!("{:x}", Sha256::digest(session.to_string())),
            }),
        }
    }
}

fn read(
    path: &Path,
    api: &ApiClient,
    role: &PrincipalRef,
) -> Result<Option<ListenerNativeSession>, CliError> {
    let Some(bytes) = state_store::MailboxRecord::read_current(&path.join(RECORD))? else {
        return Ok(None);
    };
    let invalid = || CliError::state("Invalid host wake enrollment authority.".into());
    let authority: Authority = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if HostWakeSource::saved(path)?.as_ref() != Some(&authority.source) {
        return Err(invalid());
    }
    state_store::require_ignored_mailbox_host_profile(&authority.source.path)?;
    let tenant = role
        .tenant
        .as_deref()
        .and_then(|tenant| tenant.parse().ok())
        .ok_or_else(invalid)?;
    let profile = authority
        .source
        .load(&api.base, tenant, &authority.canonical_role)?;
    profile.expected_session().map(Some)
}

pub(super) fn observe(path: &Path, api: &ApiClient, role: &PrincipalRef) -> Observation {
    match read(path, api, role) {
        Ok(Some(session)) => Observation::Verified(session),
        Ok(None) => Observation::Missing,
        Err(_) => Observation::Unavailable,
    }
}
