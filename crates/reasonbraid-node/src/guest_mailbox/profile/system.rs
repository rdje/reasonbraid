//! Closed operator configuration for the system-trust mailbox startup.
use super::{
    check_envelope, check_paths, refused, valid_lifetimes, Profile, MAX_MAILBOX_PROFILE_JSON_BYTES,
};
use crate::configuration_file::HeldConfiguration;
use serde::Deserialize;
use std::{io, time::Duration};

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    version: u8,
    profile: Profile,
    runtime_profile: String,
    artifacts: String,
    provider_profile: String,
    host_control_port: u16,
    startup_lifetime_ms: u64,
    call_lifetime_ms: u64,
}

/// Version 2 system-trust mailbox configuration. The profile names and
/// limits describe local operator intent. Startup and admission own execution.
#[derive(Clone)]
pub struct GuestSystemMailboxProfile {
    data: Data,
}

impl std::fmt::Debug for GuestSystemMailboxProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemMailboxProfile { system provider operator data }")
    }
}

impl GuestSystemMailboxProfile {
    /// Parse only the closed system profile object. Referenced inputs stay unopened.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        check_envelope(bytes)?;
        let data: Data = serde_json::from_slice(bytes).map_err(|_| refused())?;
        check_paths(&[
            data.runtime_profile.as_str(),
            data.artifacts.as_str(),
            data.provider_profile.as_str(),
        ])?;
        if data.version != 2
            || data.host_control_port == 0
            || !valid_lifetimes(data.startup_lifetime_ms, data.call_lifetime_ms)
        {
            return Err(refused());
        }
        let Profile::Mailbox = data.profile;
        Ok(Self { data })
    }

    /// Retain the protected profile source for the checks at startup boundaries.
    pub fn hold_file(relative: &str) -> io::Result<HeldGuestSystemMailboxProfile> {
        let source = HeldConfiguration::open(relative, MAX_MAILBOX_PROFILE_JSON_BYTES)?;
        let profile = Self::parse(source.bytes())?;
        source.check()?;
        Ok(HeldGuestSystemMailboxProfile { source, profile })
    }

    pub fn runtime_profile(&self) -> &str {
        &self.data.runtime_profile
    }

    pub fn artifacts(&self) -> &str {
        &self.data.artifacts
    }

    pub fn provider_profile(&self) -> &str {
        &self.data.provider_profile
    }

    pub fn host_control_port(&self) -> u16 {
        self.data.host_control_port
    }

    pub fn startup_lifetime(&self) -> Duration {
        Duration::from_millis(self.data.startup_lifetime_ms)
    }

    pub fn call_lifetime(&self) -> Duration {
        Duration::from_millis(self.data.call_lifetime_ms)
    }
}

/// The original protected version 2 profile and its immutable parsed data.
#[must_use = "retain the original system mailbox profile through its consumer"]
pub struct HeldGuestSystemMailboxProfile {
    source: HeldConfiguration,
    profile: GuestSystemMailboxProfile,
}

impl std::fmt::Debug for HeldGuestSystemMailboxProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HeldGuestSystemMailboxProfile { retained operator source }")
    }
}

impl HeldGuestSystemMailboxProfile {
    pub fn profile(&self) -> &GuestSystemMailboxProfile {
        &self.profile
    }

    /// Recheck the original protected file's identity and bytes.
    pub fn check_source(&self) -> io::Result<()> {
        self.source.check()
    }
}
