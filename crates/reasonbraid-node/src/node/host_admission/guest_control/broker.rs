//! Explicit broker preparation data; the protocol1 launcher remains unchanged.
use std::io;

use super::super::control::{relative_path, HOST_CONTROL_FRAME_BYTES};
use super::{HostGuestCallPolicy, PreparedHostGuest};

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "fixed guest broker preparation refused",
    )
}

impl PreparedHostGuest {
    /// Encode serial preparation from this original scope/config: protocol4
    /// for the selected task source, protocol3 for other serial sources.
    /// This opens no input or channel and grants no launch, VM or provider work.
    /// Pool capacity comes from actual startup ownership, never these labels.
    pub fn serial_broker_preparation_frame(
        &self,
        policy: &HostGuestCallPolicy,
        fixture_certificate: &str,
    ) -> io::Result<Vec<u8>> {
        self.serial_broker_frame_with_lifetime(
            policy,
            fixture_certificate,
            self.config().lifetime_ms(),
        )
    }

    /// Managed launch must derive remaining time after the causal clock preface.
    pub(super) fn serial_broker_frame_with_lifetime(
        &self,
        policy: &HostGuestCallPolicy,
        fixture_certificate: &str,
        lifetime_ms: u64,
    ) -> io::Result<Vec<u8>> {
        self.check_broker_policy(policy, fixture_certificate)?;
        let frame = super::serial_wire::preparation_frame(
            &self.scope().scope_id,
            self.config(),
            policy,
            fixture_certificate,
            lifetime_ms,
        )?;
        self.check()?;
        Ok(frame)
    }

    /// Encode protocol2 preparation from original scope/config and host policy.
    /// The fixture certificate is a canonical operator path, not guest input.
    /// This opens no file, writes no channel and grants no VM/provider work.
    /// The existing protocol1 launch method does not send or accept this frame.
    pub fn broker_preparation_frame(
        &self,
        policy: &HostGuestCallPolicy,
        fixture_certificate: &str,
    ) -> io::Result<Vec<u8>> {
        self.broker_frame_with_lifetime(policy, fixture_certificate, self.config().lifetime_ms())
    }

    /// Original managed launch supplies only its contained remaining duration,
    /// after consuming the fixed child's earlier clock-started preface.
    pub(super) fn broker_frame_with_lifetime(
        &self,
        policy: &HostGuestCallPolicy,
        fixture_certificate: &str,
        lifetime_ms: u64,
    ) -> io::Result<Vec<u8>> {
        self.check_broker_policy(policy, fixture_certificate)?;
        let config = self.config();
        if lifetime_ms == 0 || lifetime_ms > config.lifetime_ms() {
            return Err(refused());
        }
        let maximum = policy.maximum();
        let dimensions = maximum.dimensions();
        let payload = serde_json::to_vec(&serde_json::json!({
            "protocol": 2, "kind": "prepare_guest_broker", "scope_id": self.scope().scope_id,
            "runtime_profile": config.runtime_profile(), "artifacts": config.artifacts(),
            "port": config.host_control_port(), "lifetime_ms": lifetime_ms,
            "provider": {
                "profile": policy.provider_profile(), "certificate": fixture_certificate,
                "port": policy.fixture_port(), "lifetime_ms": policy.lifetime_ms().min(lifetime_ms),
                "maximum": {
                    "calls": dimensions.calls, "input_tokens": dimensions.input_tokens,
                    "output_tokens": dimensions.output_tokens,
                    "wall_clock_seconds": dimensions.wall_clock_seconds,
                    "request_bytes": maximum.request_bytes(), "response_bytes": maximum.response_bytes(),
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
        self.check()?;
        Ok(frame)
    }

    /// Preserve original static policy/path refusal before any child starts.
    pub(super) fn check_broker_policy(
        &self,
        policy: &HostGuestCallPolicy,
        fixture_certificate: &str,
    ) -> io::Result<()> {
        self.check()?;
        relative_path(fixture_certificate)?;
        if fixture_certificate == policy.provider_profile()
            || policy.lifetime_ms() > self.config().lifetime_ms()
        {
            return Err(refused());
        }
        Ok(())
    }
}
