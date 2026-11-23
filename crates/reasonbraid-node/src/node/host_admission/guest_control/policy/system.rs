//! Separate system-trust call configuration DATA; no original execution custody.
use std::{io, time::Duration};

use super::{relative_path, HostBudgetLimits};

/// Host-selected protected provider reference and finite one-call bounds.
/// This contains no fixture route, CA, endpoint, credential or Node grant.
#[derive(Clone)]
pub struct HostGuestSystemCallPolicy {
    provider_profile: String,
    maximum: HostBudgetLimits,
    lifetime_ms: u64,
}

impl std::fmt::Debug for HostGuestSystemCallPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostGuestSystemCallPolicy { private operator DATA }")
    }
}

impl HostGuestSystemCallPolicy {
    /// Validate a canonical repository-relative profile and the existing positive
    /// finite one-call/token/time/byte envelope. Lifetime1..=30000ms fits its wall
    /// bound. Opens no referenced object and creates no dispatch permission.
    pub fn new(
        provider_profile: &str,
        maximum: HostBudgetLimits,
        lifetime_ms: u64,
    ) -> io::Result<Self> {
        relative_path(provider_profile)?;
        let dimensions = maximum.dimensions();
        if dimensions.calls != Some(1)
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
                "invalid bounded system provider call policy",
            ));
        }
        Ok(Self {
            provider_profile: provider_profile.into(),
            maximum,
            lifetime_ms,
        })
    }

    pub fn provider_profile(&self) -> &str {
        &self.provider_profile
    }

    pub fn maximum(&self) -> HostBudgetLimits {
        self.maximum
    }

    pub fn lifetime_ms(&self) -> u64 {
        self.lifetime_ms
    }
}
