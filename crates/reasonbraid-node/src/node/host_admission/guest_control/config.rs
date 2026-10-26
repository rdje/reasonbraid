//! Fixed operator data; protected sources and original admission remain separate.
use std::io;

use super::super::control::relative_path;

/// Immutable configuration for fixed guest-worker preparation.
/// Paths remain data until protected preparation validates their original
/// objects. Copying configuration grants no worker, VM or spending authority.
#[derive(Clone)]
pub struct HostGuestConfig {
    runtime_profile: String,
    artifacts: String,
    host_control_port: u16,
    lifetime_ms: u64,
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
        })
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
