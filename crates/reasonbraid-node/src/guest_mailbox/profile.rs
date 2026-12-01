//! Dedicated protected operator DATA; no generic/task root or runtime selection.
use std::{io, time::Duration};

use reasonbraid_core::MAX_MAILBOX_BODY_BYTES;
use serde::Deserialize;

use super::Profile;

mod system;
pub use system::{GuestSystemMailboxProfile, HeldGuestSystemMailboxProfile};

/// Complete operator JSON allowance, before deserialization.
pub const MAX_MAILBOX_PROFILE_JSON_BYTES: usize = 8192;
/// Finite space for CLI framing, diagnostics, progress and other console data.
/// This is an allowance, not a promise about arbitrary producer output.
pub const MAILBOX_CLI_OTHER_BYTES: usize = 128 * 1024;
/// Six encoded bytes per raw answer byte plus the separate other-output budget.
/// Future actual capture must enforce this combined stdout/stderr ceiling.
pub const MAX_MAILBOX_CLI_CAPTURE_BYTES: usize =
    6 * MAX_MAILBOX_BODY_BYTES + MAILBOX_CLI_OTHER_BYTES;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    version: u8,
    profile: Profile,
    runtime_profile: String,
    artifacts: String,
    provider_profile: String,
    certificate: String,
    host_control_port: u16,
    fixture_port: u16,
    startup_lifetime_ms: u64,
    call_lifetime_ms: u64,
}

/// Immutable, cloneable operator intent for the distinct mailbox integration.
/// Parsing/loading creates no original owner, hold, resource budget, held source,
/// credential, child or execution permission. There is no HostGuestConfig/task
/// conversion. Fixed capacities are design requirements, not installed facts.
#[derive(Clone)]
pub struct GuestMailboxProfile {
    data: Data,
}

/// Retained protected operator file and its immutable mailbox profile data.
/// This owns no mailbox host, Call, runtime, credential or execution permission.
/// Keep this owner through its consumer; cloned profile data cannot replace it.
#[must_use = "retain the protected profile source through its consumer's cleanup"]
pub struct HeldGuestMailboxProfile {
    source: crate::configuration_file::HeldConfiguration,
    profile: GuestMailboxProfile,
}

impl std::fmt::Debug for HeldGuestMailboxProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HeldGuestMailboxProfile { retained operator source; no execution permit }")
    }
}

impl HeldGuestMailboxProfile {
    /// Immutable operator snapshot only. Use check_source after waits; neither
    /// this view nor a successful source check grants continuing admission.
    pub fn profile(&self) -> &GuestMailboxProfile {
        &self.profile
    }

    /// Revalidate the original file's exact bytes, identity and protected name
    /// under the current repository root. Usable after expiry for inspection;
    /// clocks, current policy, original host/Call and source admission are separate.
    pub fn check_source(&self) -> io::Result<()> {
        self.source.check()
    }
}
impl std::fmt::Debug for GuestMailboxProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestMailboxProfile { protected operator DATA; no runtime permit }")
    }
}

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid bounded mailbox profile data",
    )
}

fn check_envelope(bytes: &[u8]) -> io::Result<()> {
    if bytes.len() > MAX_MAILBOX_PROFILE_JSON_BYTES
        || bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{')
    {
        return Err(refused());
    }
    Ok(())
}

fn overlaps(left: &str, right: &str) -> bool {
    left == right
        || left
            .strip_prefix(right)
            .is_some_and(|tail| tail.starts_with('/'))
        || right
            .strip_prefix(left)
            .is_some_and(|tail| tail.starts_with('/'))
}

fn check_paths(paths: &[&str]) -> io::Result<()> {
    for (index, path) in paths.iter().enumerate() {
        crate::configuration_path::relative(path).map_err(|_| refused())?;
        if paths[..index].iter().any(|earlier| overlaps(path, earlier)) {
            return Err(refused());
        }
    }
    Ok(())
}

fn valid_lifetimes(startup_ms: u64, call_ms: u64) -> bool {
    (1..=30000).contains(&startup_ms) && (1..=startup_ms).contains(&call_ms)
}

impl GuestMailboxProfile {
    /// Hold the trusted operator-selected profile file, not just decoded DATA.
    /// No referenced runtime/provider/certificate/artifact is opened. This
    /// creates filesystem custody only, never original mailbox host custody.
    pub fn hold_file(relative: &str) -> io::Result<HeldGuestMailboxProfile> {
        let source = crate::configuration_file::HeldConfiguration::open(
            relative,
            MAX_MAILBOX_PROFILE_JSON_BYTES,
        )?;
        let profile = Self::parse(source.bytes())?;
        source.check()?;
        Ok(HeldGuestMailboxProfile { source, profile })
    }

    /// Read only the protected repository-local operator file, using the shared
    /// same-volume/no-links/no-ACL/no-nested-repository reader. The snapshot is
    /// DATA; no referenced runtime/provider/certificate/artifact is opened or
    /// retained, and this is not a continuing attestation of the profile name.
    pub fn load_file(relative: &str) -> io::Result<Self> {
        Self::parse(&crate::configuration_file::read(
            relative,
            MAX_MAILBOX_PROFILE_JSON_BYTES,
        )?)
    }

    /// Closed version1 mailbox profile object with exact integer types, canonical
    /// disjoint paths, distinct nonzero ports and lifetimes 1..=30000ms, call
    /// no longer than startup. Actual work uses the original hold's resources
    /// and the minimum of these requested durations and its first remaining cut.
    /// Input/answer/source/capture capacities cannot be overridden by JSON.
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        check_envelope(bytes)?;
        let data: Data = serde_json::from_slice(bytes).map_err(|_| refused())?;
        check_paths(&[
            data.runtime_profile.as_str(),
            data.artifacts.as_str(),
            data.provider_profile.as_str(),
            data.certificate.as_str(),
        ])?;
        if data.version != 1
            || data.host_control_port == 0
            || data.fixture_port == 0
            || data.host_control_port == data.fixture_port
            || !valid_lifetimes(data.startup_lifetime_ms, data.call_lifetime_ms)
        {
            return Err(refused());
        }
        // Closed enum deserialization already excludes every other family.
        let Profile::Mailbox = data.profile;
        Ok(Self { data })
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
    pub fn certificate(&self) -> &str {
        &self.data.certificate
    }
    pub fn host_control_port(&self) -> u16 {
        self.data.host_control_port
    }
    pub fn fixture_port(&self) -> u16 {
        self.data.fixture_port
    }
    pub fn startup_lifetime(&self) -> Duration {
        Duration::from_millis(self.data.startup_lifetime_ms)
    }
    pub fn call_lifetime(&self) -> Duration {
        Duration::from_millis(self.data.call_lifetime_ms)
    }
}

#[cfg(test)]
mod cli_tests;
#[cfg(test)]
mod tests;
