//! Fixed operator data; protected sources and original admission remain separate.
use std::io;

use super::super::control::relative_path;
use super::HostGuestCallPolicy;

/// Trusted out-of-band fixed serial data, not a permit or SDK request payload.
#[derive(Clone)]
pub struct HostGuestPreparationConfig {
    guest: HostGuestConfig,
    policy: HostGuestCallPolicy,
    certificate: String,
}
impl std::fmt::Debug for HostGuestPreparationConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostGuestPreparationConfig { private fixed operator data }")
    }
}
impl HostGuestPreparationConfig {
    /// Validate the existing canonical repository-relative CA label. Opens no
    /// profile, key or artifact; original protected preparation remains required.
    pub fn new(
        guest: HostGuestConfig,
        policy: HostGuestCallPolicy,
        certificate: &str,
    ) -> io::Result<Self> {
        relative_path(certificate)?;
        Ok(Self {
            guest,
            policy,
            certificate: certificate.into(),
        })
    }
    pub(crate) fn require_serial_actions(mut self) -> Self {
        self.guest.serial_actions = true;
        self
    }
    pub fn guest(&self) -> &HostGuestConfig {
        &self.guest
    }
    pub fn policy(&self) -> &HostGuestCallPolicy {
        &self.policy
    }
    pub fn certificate(&self) -> &str {
        &self.certificate
    }
    pub fn into_parts(self) -> (HostGuestConfig, HostGuestCallPolicy, String) {
        (self.guest, self.policy, self.certificate)
    }
}

/// Immutable configuration for fixed guest-worker preparation.
/// Paths remain data until protected preparation validates their original
/// objects. Copying configuration grants no worker, VM or spending authority.
#[derive(Clone)]
pub struct HostGuestConfig {
    runtime_profile: String,
    artifacts: String,
    host_control_port: u16,
    lifetime_ms: u64,
    serial_actions: bool,
    serial_task: bool,
}
impl std::fmt::Debug for HostGuestConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostGuestConfig { private fixed preparation data }")
    }
}
impl HostGuestConfig {
    /// Validate canonical bounded repository-relative paths, nonzero host
    /// control port and the existing private prepare lifetime 1..=30000ms.
    /// Opens no file and selects no command, endpoint, identity or receipt.
    pub fn new(
        runtime_profile: &str,
        artifacts: &str,
        host_control_port: u16,
        lifetime_ms: u64,
    ) -> io::Result<Self> {
        relative_path(runtime_profile)?;
        relative_path(artifacts)?;
        if runtime_profile == artifacts
            || host_control_port == 0
            || !(1..=30000).contains(&lifetime_ms)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid fixed guest preparation configuration",
            ));
        }
        Ok(Self {
            runtime_profile: runtime_profile.into(),
            artifacts: artifacts.into(),
            host_control_port,
            lifetime_ms,
            serial_actions: false,
            serial_task: false,
        })
    }
    pub(crate) fn requires_serial_actions(&self) -> bool {
        self.serial_actions
    }
    pub(crate) fn requires_task_input(&self) -> bool {
        self.serial_task
    }
    pub(super) fn select_task_input(&mut self) -> io::Result<()> {
        if self.serial_actions {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "exclusive fixed task configuration required",
            ));
        }
        self.serial_task = true;
        Ok(())
    }
    pub fn runtime_profile(&self) -> &str {
        &self.runtime_profile
    }
    pub fn artifacts(&self) -> &str {
        &self.artifacts
    }
    pub fn host_control_port(&self) -> u16 {
        self.host_control_port
    }
    pub fn lifetime_ms(&self) -> u64 {
        self.lifetime_ms
    }
}
