//! Closed system Task preparation/readiness DATA; no receive or dispatch grant.
use std::io;

use super::frame::ReadyKind;
use super::{GuestControlReady, HostGuestConfig, HostGuestSystemCallPolicy, PreparedHostGuest};
use crate::node::host_admission::control::{
    GUEST_SYSTEM_TASK_BROKER_SCRIPT, HOST_CONTROL_FRAME_BYTES,
};

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "private system Task wire data refused",
    )
}

fn identifier(scope: &str) -> bool {
    !scope.is_empty()
        && scope.len() <= 256
        && scope
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

pub(super) fn preparation_frame(
    scope: &str,
    config: &HostGuestConfig,
    policy: &HostGuestSystemCallPolicy,
    remaining_ms: u64,
) -> io::Result<Vec<u8>> {
    if !identifier(scope)
        || !config.requires_task_input()
        || config.requires_serial_actions()
        || policy.lifetime_ms() > config.lifetime_ms()
        || remaining_ms == 0
        || remaining_ms > config.lifetime_ms()
    {
        return Err(refused());
    }
    let maximum = policy.maximum();
    let dimensions = maximum.dimensions();
    let payload = serde_json::to_vec(&serde_json::json!({
        "protocol":5, "kind":"prepare_guest_system_task_broker", "scope_id":scope,
        "runtime_profile":config.runtime_profile(), "artifacts":config.artifacts(),
        "port":config.host_control_port(), "lifetime_ms":remaining_ms,
        "provider":{
            "profile":policy.provider_profile(),
            "lifetime_ms":policy.lifetime_ms().min(remaining_ms),
            "maximum":{
                "calls":dimensions.calls, "input_tokens":dimensions.input_tokens,
                "output_tokens":dimensions.output_tokens,
                "wall_clock_seconds":dimensions.wall_clock_seconds,
                "request_bytes":maximum.request_bytes(), "response_bytes":maximum.response_bytes(),
            },
        },
    }))
    .map_err(|_| refused())?;
    if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
        return Err(refused());
    }
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

fn parse_readiness(payload: &[u8], scope: &str) -> io::Result<GuestControlReady> {
    if !identifier(scope) {
        return Err(refused());
    }
    GuestControlReady::parse(payload, scope, ReadyKind::SystemTaskBroker)
}

impl PreparedHostGuest {
    fn check_system_task_source(&self) -> io::Result<()> {
        self.check()?;
        if self.control.task_run().is_none()
            || !self.config().requires_task_input()
            || self.config().requires_serial_actions()
            || self.sources.script() != GUEST_SYSTEM_TASK_BROKER_SCRIPT
        {
            return Err(refused());
        }
        Ok(())
    }

    /// Check static original source/configuration containment, not admission.
    pub(super) fn check_system_task_policy(
        &self,
        policy: &HostGuestSystemCallPolicy,
    ) -> io::Result<()> {
        self.check_system_task_source()?;
        let maximum = policy.maximum();
        if policy.lifetime_ms() > self.config().lifetime_ms()
            || !self
                .scope()
                .limits
                .dimensions()
                .covers(&maximum.dimensions())
            || maximum.request_bytes() > self.scope().limits.request_bytes()
            || maximum.response_bytes() > self.scope().limits.response_bytes()
        {
            return Err(refused());
        }
        Ok(())
    }

    /// Encode preparation5 from actual original Task/source and system policy.
    /// This public snapshot writes nothing and establishes no causal time or
    /// grant. Actual launch must derive remaining life after the child preface.
    pub fn system_task_preparation_frame(
        &self,
        policy: &HostGuestSystemCallPolicy,
    ) -> io::Result<Vec<u8>> {
        self.system_task_frame_with_lifetime(policy, self.config().lifetime_ms())
    }

    /// Only the fixed launcher may supply its original contained remaining life.
    pub(super) fn system_task_frame_with_lifetime(
        &self,
        policy: &HostGuestSystemCallPolicy,
        remaining_ms: u64,
    ) -> io::Result<Vec<u8>> {
        self.check_system_task_policy(policy)?;
        let frame = preparation_frame(&self.scope().scope_id, self.config(), policy, remaining_ms)?;
        self.check()?;
        Ok(frame)
    }

    /// Parse closed Ready5 under original source/cut inspection. Labels supply
    /// no original channel receipt, execution, cleanup or spending permission.
    pub fn parse_system_task_readiness(&self, payload: &[u8]) -> io::Result<GuestControlReady> {
        self.check_system_task_source()?;
        let ready = parse_readiness(payload, &self.scope().scope_id)?;
        self.check()?;
        Ok(ready)
    }
}

#[cfg(test)]
mod tests;
