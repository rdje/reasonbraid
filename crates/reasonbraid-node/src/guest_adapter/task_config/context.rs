//! Separate context configuration DATA; legacy parser and CLI remain version1.
use super::{file, GuestTaskWorkerConfig, MAX_TASK_WORKER_CONFIG_BYTES};
use crate::{HostBudgetLimits, HostGuestPreparationConfig};
use std::{io, time::Duration};

/// Closed version2 operator DATA for explicit original context Worker selection.
/// Same finite bounds as version1; no work/context DTO or execution permission.
#[derive(Clone)]
pub struct GuestContextTaskWorkerConfig(GuestTaskWorkerConfig);

impl std::fmt::Debug for GuestContextTaskWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestContextTaskWorkerConfig { fixed synthetic context operator data }")
    }
}

impl GuestContextTaskWorkerConfig {
    /// Exact version2 with the existing closed fields/8192-byte/finite bounds.
    /// Opens no referenced paths and cannot create context or original custody.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        GuestTaskWorkerConfig::parse_version(bytes, 2).map(Self)
    }
    /// Snapshot only the protected repository-local settings file, not its inputs.
    pub fn load_file(relative: &str) -> io::Result<Self> {
        Self::parse(&file::read(relative)?)
    }
    /// Retain the same bounded protected source through later startup waits.
    pub fn hold_file(relative: &str) -> io::Result<HeldGuestContextTaskWorkerConfig> {
        let source = crate::configuration_file::HeldConfiguration::open(
            relative,
            MAX_TASK_WORKER_CONFIG_BYTES,
        )?;
        let config = Self::parse(source.bytes())?;
        source.check()?;
        Ok(HeldGuestContextTaskWorkerConfig { source, config })
    }
    pub fn limits(&self) -> HostBudgetLimits {
        self.0.limits()
    }
    pub fn lifetime(&self) -> Duration {
        self.0.lifetime()
    }
    pub fn preparation(&self) -> &HostGuestPreparationConfig {
        self.0.preparation()
    }
    pub(crate) fn work_config(&self) -> &GuestTaskWorkerConfig {
        &self.0
    }
}

/// Held operator DATA only; its descriptor supplies no continuing execution grant.
#[must_use = "retain and recheck the original context settings source after startup waits"]
pub struct HeldGuestContextTaskWorkerConfig {
    source: crate::configuration_file::HeldConfiguration,
    config: GuestContextTaskWorkerConfig,
}
impl std::fmt::Debug for HeldGuestContextTaskWorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "HeldGuestContextTaskWorkerConfig { retained operator DATA; no execution permit }",
        )
    }
}
impl HeldGuestContextTaskWorkerConfig {
    pub fn config(&self) -> &GuestContextTaskWorkerConfig {
        &self.config
    }
    pub fn check_source(&self) -> io::Result<()> {
        self.source.check()
    }
}
