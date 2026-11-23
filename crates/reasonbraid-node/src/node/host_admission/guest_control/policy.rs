//! Host-selected per-call data; original request and admission custody bind it later.
use std::io;
use std::time::Duration;

use super::super::control::relative_path;
use crate::HostBudgetLimits;

mod system;
pub use system::HostGuestSystemCallPolicy;

/// Immutable policy for one fixed synthetic provider call from a guest broker.
/// The profile selects protected operator configuration, never guest selectors.
/// Cloning this data creates no hold, dispatch, credential or execution permit.
#[derive(Clone)]
pub struct HostGuestCallPolicy {
    provider_profile: String,
    fixture_port: u16,
    maximum: HostBudgetLimits,
    lifetime_ms: u64,
}

impl std::fmt::Debug for HostGuestCallPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostGuestCallPolicy { private operator data }")
    }
}

impl HostGuestCallPolicy {
    /// Require a canonical repository-relative provider profile, nonzero local
    /// fixture port, exactly one call and positive finite token/time/byte maxima.
    /// The fixed preparation lifetime is 1..=30000ms within the call wall bound.
    /// Opens no profile or credential and binds no original request or Node turn.
    pub fn new(
        provider_profile: &str,
        fixture_port: u16,
        maximum: HostBudgetLimits,
        lifetime_ms: u64,
    ) -> io::Result<Self> {
        relative_path(provider_profile)?;
        let dimensions = maximum.dimensions();
        if fixture_port == 0
            || dimensions.calls != Some(1)
            || dimensions.input_tokens.unwrap_or(0) == 0
            || dimensions.output_tokens.unwrap_or(0) == 0
            || dimensions.wall_clock_seconds.unwrap_or(0) == 0
            || maximum.request_bytes() == 0
            || maximum.response_bytes() == 0
            || !(1..=30000).contains(&lifetime_ms)
            || Duration::from_millis(lifetime_ms)
                > Duration::from_secs(dimensions.wall_clock_seconds.unwrap_or(0))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid fixed guest call policy",
            ));
        }
        Ok(Self {
            provider_profile: provider_profile.into(),
            fixture_port,
            maximum,
            lifetime_ms,
        })
    }

    pub fn provider_profile(&self) -> &str {
        &self.provider_profile
    }

    pub fn fixture_port(&self) -> u16 {
        self.fixture_port
    }

    pub fn maximum(&self) -> HostBudgetLimits {
        self.maximum
    }

    pub fn lifetime_ms(&self) -> u64 {
        self.lifetime_ms
    }
}
