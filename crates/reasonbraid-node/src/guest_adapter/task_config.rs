//! Bounded operator data for the fixed synthetic task route; no admission.
use std::io;
use std::time::Duration;

use reasonbraid_core::BudgetDimensions;
use serde::Deserialize;

use crate::{HostBudgetLimits, HostGuestCallPolicy, HostGuestConfig, HostGuestPreparationConfig};

mod context;
mod file;
mod system;
pub use context::{GuestContextTaskWorkerConfig, HeldGuestContextTaskWorkerConfig};
pub use system::{
    GuestSystemContextTaskWorkerConfig, GuestSystemTaskWorkerConfig,
    HeldGuestSystemContextTaskWorkerConfig, HeldGuestSystemTaskWorkerConfig,
};

/// Design ceiling for the complete operator JSON, before deserialization.
pub const MAX_TASK_WORKER_CONFIG_BYTES: usize = 8192;
// Operator ceiling matching the existing bounded serial startup contract.
const MAX_TASK_WORKER_CALLS: u64 = 8;

/// Cloneable trusted configuration data. Parsing opens no file, runtime, key or
/// journal and creates no original owner, producer permission or qualification.
#[derive(Clone)]
pub struct GuestTaskWorkerConfig {
    limits: HostBudgetLimits,
    lifetime_ms: u64,
    preparation: HostGuestPreparationConfig,
}

impl std::fmt::Debug for GuestTaskWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestTaskWorkerConfig { fixed synthetic operator data }")
    }
}

/// Retained protected operator DATA, not Task or producer custody.
#[must_use = "retain the operator source and recheck it after startup waits"]
pub struct HeldGuestTaskWorkerConfig {
    source: crate::configuration_file::HeldConfiguration,
    config: GuestTaskWorkerConfig,
}

impl std::fmt::Debug for HeldGuestTaskWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HeldGuestTaskWorkerConfig { retained operator DATA; no execution permit }")
    }
}

impl HeldGuestTaskWorkerConfig {
    pub fn config(&self) -> &GuestTaskWorkerConfig {
        &self.config
    }

    /// As-of original source identity/name/protection/bytes check. This supplies
    /// no continuing attestation or permission to execute a Task.
    pub fn check_source(&self) -> io::Result<()> {
        self.source.check()
    }
}

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "invalid bounded synthetic task worker configuration",
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u8,
    turn: Turn,
    guest: Guest,
    call: Call,
    certificate: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    limits: Limits,
    lifetime_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Guest {
    runtime_profile: String,
    artifacts: String,
    host_control_port: u16,
    lifetime_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    provider_profile: String,
    fixture_port: u16,
    limits: Limits,
    lifetime_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Limits {
    calls: u64,
    input_tokens: u64,
    output_tokens: u64,
    wall_clock_seconds: u64,
    request_bytes: u64,
    response_bytes: u64,
}

impl Limits {
    fn bounded(self) -> io::Result<HostBudgetLimits> {
        if [
            self.calls,
            self.input_tokens,
            self.output_tokens,
            self.wall_clock_seconds,
            self.request_bytes,
            self.response_bytes,
        ]
        .contains(&0)
        {
            return Err(refused());
        }
        HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(self.calls),
                input_tokens: Some(self.input_tokens),
                output_tokens: Some(self.output_tokens),
                wall_clock_seconds: Some(self.wall_clock_seconds),
            },
            self.request_bytes,
            self.response_bytes,
        )
        .map_err(|_| refused())
    }
}

impl GuestTaskWorkerConfig {
    /// Read at most8192 bytes from an owned, protected regular file below the
    /// current repository root, then apply the same closed data-only parser.
    /// Every path component is canonical, on the root volume and opened without
    /// following links. Nested repositories, extra hard links, writable group/
    /// other permissions and extended ACLs refuse. Only macOS/Linux are supported
    /// for these descriptor checks. Opens no referenced runtime/profile/key.
    pub fn load_file(relative: &str) -> io::Result<Self> {
        Self::parse(&file::read(relative)?)
    }

    /// Hold only the bounded protected repository-local settings source. Paths
    /// named inside remain unopened; the ordinary snapshot loader is unchanged.
    pub fn hold_file(relative: &str) -> io::Result<HeldGuestTaskWorkerConfig> {
        let source = crate::configuration_file::HeldConfiguration::open(
            relative,
            MAX_TASK_WORKER_CONFIG_BYTES,
        )?;
        let config = Self::parse(source.bytes())?;
        source.check()?;
        Ok(HeldGuestTaskWorkerConfig { source, config })
    }

    /// Parse closed version1 JSON with exact unsigned integers and canonical
    /// repository-relative paths. Unknown/duplicate fields refuse at every level.
    /// Turn lifetime is 1..=30000ms, greater than the guest lifetime and within
    /// its finite wall envelope. The call fits both that envelope and the guest
    /// lifetime. Actual remaining time and original admission are checked later;
    /// this layout does not guarantee startup time or successful execution.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        Self::parse_version(bytes, 1)
    }

    // Only the two fixed typed parsers select an exact operator DATA version.
    // Neither version creates an original Node/context/producer owner.
    fn parse_version(bytes: &[u8], version: u8) -> io::Result<Self> {
        if bytes.is_empty() || bytes.len() > MAX_TASK_WORKER_CONFIG_BYTES {
            return Err(refused());
        }
        let wire: Envelope = serde_json::from_slice(bytes).map_err(|_| refused())?;
        let limits = wire.turn.limits.bounded()?;
        let maximum = wire.call.limits.bounded()?;
        if wire.version != version
            || limits.dimensions().calls.unwrap_or(0) > MAX_TASK_WORKER_CALLS
            || !(1..=30000).contains(&wire.turn.lifetime_ms)
            || wire.guest.lifetime_ms >= wire.turn.lifetime_ms
            || wire.call.lifetime_ms > wire.guest.lifetime_ms
            || Duration::from_millis(wire.turn.lifetime_ms)
                > Duration::from_secs(limits.dimensions().wall_clock_seconds.unwrap_or(0))
            || !limits.dimensions().covers(&maximum.dimensions())
            || maximum.request_bytes() > limits.request_bytes()
            || maximum.response_bytes() > limits.response_bytes()
            || wire.guest.host_control_port == wire.call.fixture_port
        {
            return Err(refused());
        }
        let guest = HostGuestConfig::new(
            &wire.guest.runtime_profile,
            &wire.guest.artifacts,
            wire.guest.host_control_port,
            wire.guest.lifetime_ms,
        )?;
        let policy = HostGuestCallPolicy::new(
            &wire.call.provider_profile,
            wire.call.fixture_port,
            maximum,
            wire.call.lifetime_ms,
        )?;
        let preparation = HostGuestPreparationConfig::new(guest, policy, &wire.certificate)?;
        Ok(Self {
            limits,
            lifetime_ms: wire.turn.lifetime_ms,
            preparation,
        })
    }

    pub fn limits(&self) -> HostBudgetLimits {
        self.limits
    }

    /// Requested data duration; the original issuer must also bound it by the
    /// actual parent window. Copying this value cannot extend an original cut.
    pub fn lifetime(&self) -> Duration {
        Duration::from_millis(self.lifetime_ms)
    }

    pub fn preparation(&self) -> &HostGuestPreparationConfig {
        &self.preparation
    }
}

#[cfg(test)]
mod tests;
