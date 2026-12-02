//! Bounded explicit operator settings for the mailbox worker; no execution.
use std::io;

use reasonbraid_core::BudgetDimensions;
use serde::Deserialize;

use crate::{HostBudgetLimits, MailboxHostCallHold};

/// Complete JSON allowance, enforced before decoding or copying referenced data.
pub const MAX_MAILBOX_WORKER_CONFIG_BYTES: usize = 8192;
const MAX_CALLS: u8 = 8;

/// Cloneable operator DATA. There is no default, runtime owner or permission
/// derived from this value. Actual admission reopens policy/profile sources and
/// checks every Call against the original held root and current restrictions.
#[derive(Clone)]
pub struct MailboxWorkerConfig {
    version: u8,
    policy: String,
    startup_profile: String,
    max_calls: u8,
    call_maximum: HostBudgetLimits,
}

impl std::fmt::Debug for MailboxWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxWorkerConfig { bounded operator DATA; no execution permit }")
    }
}

/// Retained protected configuration file only, not mailbox or producer custody.
#[must_use = "retain the operator source through its consumer and recheck after waits"]
pub struct HeldMailboxWorkerConfig {
    source: crate::configuration_file::HeldConfiguration,
    config: MailboxWorkerConfig,
}

impl std::fmt::Debug for HeldMailboxWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HeldMailboxWorkerConfig { retained operator source; no execution permit }")
    }
}

impl HeldMailboxWorkerConfig {
    pub fn config(&self) -> &MailboxWorkerConfig {
        &self.config
    }

    /// Recheck the actual original source identity, protected name and exact
    /// bytes. This as-of check supplies no continuing admission or outcome.
    pub fn check_source(&self) -> io::Result<()> {
        self.source.check()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u8,
    policy: String,
    startup_profile: String,
    max_calls: u8,
    call_maximum: Maximum,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Maximum {
    calls: u64,
    input_tokens: u64,
    output_tokens: u64,
    wall_clock_seconds: u64,
    request_bytes: u64,
    response_bytes: u64,
}

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid bounded mailbox worker configuration",
    )
}

impl MailboxWorkerConfig {
    /// Read only the protected repository-local configuration file. Referenced
    /// policy/profile/runtime/provider/key paths remain unopened. This snapshot
    /// retains no source attestation; hold_file retains the actual descriptor.
    pub fn load_file(relative: &str) -> io::Result<Self> {
        Self::parse(&crate::configuration_file::read(
            relative,
            MAX_MAILBOX_WORKER_CONFIG_BYTES,
        )?)
    }

    /// Hold and recheck the actual protected source through the shared bounded,
    /// same-volume/no-links/no-ACL/no-nested-repository reader (macOS/Linux).
    /// Only this configuration source is opened; there is no producer startup.
    pub fn hold_file(relative: &str) -> io::Result<HeldMailboxWorkerConfig> {
        let source = crate::configuration_file::HeldConfiguration::open(
            relative,
            MAX_MAILBOX_WORKER_CONFIG_BYTES,
        )?;
        let config = Self::parse(source.bytes())?;
        source.check()?;
        Ok(HeldMailboxWorkerConfig { source, config })
    }

    /// Closed named versions 1 (fixture) and 2 (system trust), with distinct
    /// repository-relative policy/startup-profile names. max_calls is an extra
    /// 1..=8 ceiling, never a terminal-frame prediction or a larger root budget.
    /// The existing Call validator checks six finite maxima, exactly one Call,
    /// positive wall time and fixed source byte caps. Permitted zeros remain
    /// hard ceilings; no limits, lifetimes or profiles are defaulted or opened.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        if bytes.is_empty() || bytes.len() > MAX_MAILBOX_WORKER_CONFIG_BYTES {
            return Err(refused());
        }
        let shape: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| refused())?;
        if !shape.is_object()
            || !shape
                .get("call_maximum")
                .is_some_and(serde_json::Value::is_object)
        {
            return Err(refused());
        }
        let data: Envelope = serde_json::from_slice(bytes).map_err(|_| refused())?;
        for path in [&data.policy, &data.startup_profile] {
            crate::configuration_path::relative(path).map_err(|_| refused())?;
        }
        if !matches!(data.version, 1 | 2)
            || !(1..=MAX_CALLS).contains(&data.max_calls)
            || data.policy == data.startup_profile
        {
            return Err(refused());
        }
        let maximum = data.call_maximum;
        let call_maximum = HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(maximum.calls),
                input_tokens: Some(maximum.input_tokens),
                output_tokens: Some(maximum.output_tokens),
                wall_clock_seconds: Some(maximum.wall_clock_seconds),
            },
            maximum.request_bytes,
            maximum.response_bytes,
        )
        .map_err(|_| refused())?;
        MailboxHostCallHold::checked_maximum(call_maximum).map_err(|_| refused())?;
        Ok(Self {
            version: data.version,
            policy: data.policy,
            startup_profile: data.startup_profile,
            max_calls: data.max_calls,
            call_maximum,
        })
    }

    pub fn version(&self) -> u8 {
        self.version
    }

    pub fn system_trust(&self) -> bool {
        self.version == 2
    }

    pub fn policy(&self) -> &str {
        &self.policy
    }
    pub fn startup_profile(&self) -> &str {
        &self.startup_profile
    }
    pub fn max_calls(&self) -> u64 {
        u64::from(self.max_calls)
    }
    pub fn call_maximum(&self) -> HostBudgetLimits {
        self.call_maximum
    }
}

#[cfg(test)]
mod configuration_checks;
