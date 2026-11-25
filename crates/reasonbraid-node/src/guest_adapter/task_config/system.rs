//! Closed system-provider operator settings DATA, separate from fixture versions.
use std::{io, time::Duration};

use serde::Deserialize;

use super::{file, Guest, Turn, MAX_TASK_WORKER_CALLS, MAX_TASK_WORKER_CONFIG_BYTES};
use crate::{HostBudgetLimits, HostGuestConfig, HostGuestSystemCallPolicy};

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "invalid bounded system task worker configuration",
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u8,
    turn: Turn,
    guest: Guest,
    call: Call,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    provider_profile: String,
    limits: super::Limits,
    lifetime_ms: u64,
}

/// Closed version3 DATA for explicit system-provider Task selection.
/// Parsing opens no referenced runtime/profile/key and creates no original Task,
/// source, provider grant or Worker route. Fixture settings remain version1/2.
#[derive(Clone)]
pub struct GuestSystemTaskWorkerConfig {
    limits: HostBudgetLimits,
    lifetime_ms: u64,
    guest: HostGuestConfig,
    call: HostGuestSystemCallPolicy,
}

impl std::fmt::Debug for GuestSystemTaskWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemTaskWorkerConfig { system provider operator DATA }")
    }
}

impl GuestSystemTaskWorkerConfig {
    /// Accept only closed version3 JSON under the original8192-byte bound.
    /// Positive finite turn/guest/call limits retain the fixture family's bounds,
    /// without accepting its CA or loopback port fields. This is configuration
    /// intent, not system trust, provider or execution qualification.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        Self::parse_version(bytes, 3)
    }

    fn parse_version(bytes: &[u8], version: u8) -> io::Result<Self> {
        if bytes.is_empty() || bytes.len() > MAX_TASK_WORKER_CONFIG_BYTES {
            return Err(refused());
        }
        let wire: Envelope = serde_json::from_slice(bytes).map_err(|_| refused())?;
        let limits = wire.turn.limits.bounded().map_err(|_| refused())?;
        let maximum = wire.call.limits.bounded().map_err(|_| refused())?;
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
        {
            return Err(refused());
        }
        let guest = HostGuestConfig::new(
            &wire.guest.runtime_profile,
            &wire.guest.artifacts,
            wire.guest.host_control_port,
            wire.guest.lifetime_ms,
        )?;
        let call = HostGuestSystemCallPolicy::new(
            &wire.call.provider_profile,
            maximum,
            wire.call.lifetime_ms,
        )?;
        Ok(Self {
            limits,
            lifetime_ms: wire.turn.lifetime_ms,
            guest,
            call,
        })
    }

    /// Snapshot only the protected settings file; referenced inputs stay unopened.
    pub fn load_file(relative: &str) -> io::Result<Self> {
        Self::parse(&file::read(relative)?)
    }

    /// Retain the original protected source for checks after future startup waits.
    pub fn hold_file(relative: &str) -> io::Result<HeldGuestSystemTaskWorkerConfig> {
        let source = crate::configuration_file::HeldConfiguration::open(
            relative,
            MAX_TASK_WORKER_CONFIG_BYTES,
        )?;
        let config = Self::parse(source.bytes())?;
        source.check()?;
        Ok(HeldGuestSystemTaskWorkerConfig { source, config })
    }

    pub fn limits(&self) -> HostBudgetLimits {
        self.limits
    }

    pub fn lifetime(&self) -> Duration {
        Duration::from_millis(self.lifetime_ms)
    }

    pub fn guest(&self) -> &HostGuestConfig {
        &self.guest
    }

    pub fn call(&self) -> &HostGuestSystemCallPolicy {
        &self.call
    }
}

/// Closed version4 system-provider context DATA; not a captured context or grant.
#[derive(Clone)]
pub struct GuestSystemContextTaskWorkerConfig(GuestSystemTaskWorkerConfig);

impl std::fmt::Debug for GuestSystemContextTaskWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemContextTaskWorkerConfig { system provider context DATA }")
    }
}

impl GuestSystemContextTaskWorkerConfig {
    /// Accept only exact version4; version3/legacy1/context2 remain distinct.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        GuestSystemTaskWorkerConfig::parse_version(bytes, 4).map(Self)
    }

    pub fn load_file(relative: &str) -> io::Result<Self> {
        Self::parse(&file::read(relative)?)
    }

    pub fn hold_file(relative: &str) -> io::Result<HeldGuestSystemContextTaskWorkerConfig> {
        let source = crate::configuration_file::HeldConfiguration::open(
            relative,
            MAX_TASK_WORKER_CONFIG_BYTES,
        )?;
        let config = Self::parse(source.bytes())?;
        source.check()?;
        Ok(HeldGuestSystemContextTaskWorkerConfig { source, config })
    }

    pub fn limits(&self) -> HostBudgetLimits {
        self.0.limits()
    }

    pub fn lifetime(&self) -> Duration {
        self.0.lifetime()
    }

    pub fn guest(&self) -> &HostGuestConfig {
        self.0.guest()
    }

    pub fn call(&self) -> &HostGuestSystemCallPolicy {
        self.0.call()
    }

    // Shared bounded settings DATA only. The owning context flow calls this
    // after binding its actual active context; no context or grant is created.
    pub(crate) fn into_work_config(self) -> GuestSystemTaskWorkerConfig {
        self.0
    }
}

/// Original protected version3 settings source; supplies no execution authority.
#[must_use = "retain and recheck the original system Task settings after startup waits"]
pub struct HeldGuestSystemTaskWorkerConfig {
    source: crate::configuration_file::HeldConfiguration,
    config: GuestSystemTaskWorkerConfig,
}

impl std::fmt::Debug for HeldGuestSystemTaskWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HeldGuestSystemTaskWorkerConfig { retained operator DATA }")
    }
}

impl HeldGuestSystemTaskWorkerConfig {
    pub fn config(&self) -> &GuestSystemTaskWorkerConfig {
        &self.config
    }

    pub fn check_source(&self) -> io::Result<()> {
        self.source.check()
    }
}

/// Original protected version4 settings source; supplies no context or grant.
#[must_use = "retain and recheck the original system context settings after startup waits"]
pub struct HeldGuestSystemContextTaskWorkerConfig {
    source: crate::configuration_file::HeldConfiguration,
    config: GuestSystemContextTaskWorkerConfig,
}

impl std::fmt::Debug for HeldGuestSystemContextTaskWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HeldGuestSystemContextTaskWorkerConfig { retained operator DATA }")
    }
}

impl HeldGuestSystemContextTaskWorkerConfig {
    pub fn config(&self) -> &GuestSystemContextTaskWorkerConfig {
        &self.config
    }

    pub fn check_source(&self) -> io::Result<()> {
        self.source.check()
    }
}

#[cfg(test)]
mod tests;
