//! Serial preparation (task4/ordinary3) and protocol3 lifecycle data.
use super::GuestCallNoticeKind;
use super::{HostGuestCallPolicy, HostGuestConfig};
use crate::node::host_admission::control::{relative_path, HOST_CONTROL_FRAME_BYTES};
use std::io;

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "private serial wire data refused",
    )
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn lifecycle_frame(scope: &str, sequence: Option<u64>, kind: &str) -> io::Result<Vec<u8>> {
    if !identifier(scope) || sequence.is_some_and(|n| !(1..=i64::MAX as u64).contains(&n)) {
        return Err(refused());
    }
    let mut value = serde_json::json!({"protocol":3,"kind":kind,"scope_id":scope});
    if let Some(sequence) = sequence {
        value["sequence"] = sequence.into();
    }
    frame(&value)
}

fn frame(value: &serde_json::Value) -> io::Result<Vec<u8>> {
    let payload = serde_json::to_vec(value).map_err(|_| refused())?;
    if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
        return Err(refused());
    }
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

pub(super) fn execution_frame(scope: &str) -> io::Result<Vec<u8>> {
    lifecycle_frame(scope, None, "execute_guest")
}

pub(super) fn source_consumed_frame(scope: &str, sequence: u64) -> io::Result<Vec<u8>> {
    lifecycle_frame(scope, Some(sequence), "source_consumed")
}

pub(super) fn notice_frame(
    scope: &str,
    sequence: u64,
    disposition: GuestCallNoticeKind,
) -> io::Result<Vec<u8>> {
    if !identifier(scope) || !(1..=i64::MAX as u64).contains(&sequence) {
        return Err(refused());
    }
    frame(&serde_json::json!({"protocol":3,"kind":"guest_call_notice",
        "scope_id":scope,"sequence":sequence,"disposition":disposition}))
}

/// Encode fixed data without opening inputs, consuming authority or starting work.
/// The eventual original caller must guard its actual preparation and supply
/// remaining time only after the child's causal preface. This is no cut/permit.
pub(super) fn preparation_frame(
    scope: &str,
    config: &HostGuestConfig,
    policy: &HostGuestCallPolicy,
    certificate: &str,
    remaining_ms: u64,
) -> io::Result<Vec<u8>> {
    relative_path(certificate)?;
    if !identifier(scope)
        || certificate == policy.provider_profile()
        || policy.lifetime_ms() > config.lifetime_ms()
        || remaining_ms == 0
        || remaining_ms > config.lifetime_ms()
    {
        return Err(refused());
    }
    let maximum = policy.maximum();
    let dimensions = maximum.dimensions();
    let payload = serde_json::to_vec(&serde_json::json!({
        "protocol":if config.requires_task_input() { 4 } else { 3 },
        "kind":if config.requires_task_input() { "prepare_guest_task_broker" } else { "prepare_guest_serial_broker" },
        "scope_id":scope,
        "runtime_profile":config.runtime_profile(), "artifacts":config.artifacts(),
        "port":config.host_control_port(), "lifetime_ms":remaining_ms,
        "provider":{
            "profile":policy.provider_profile(), "certificate":certificate,
            "port":policy.fixture_port(), "lifetime_ms":policy.lifetime_ms().min(remaining_ms),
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

#[cfg(test)]
fn parse_readiness(payload: &[u8], expected_scope: &str) -> io::Result<super::GuestControlReady> {
    if !identifier(expected_scope) {
        return Err(refused());
    }
    super::GuestControlReady::parse(
        payload,
        expected_scope,
        super::frame::ReadyKind::SerialBroker,
    )
}

#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
mod tests;
