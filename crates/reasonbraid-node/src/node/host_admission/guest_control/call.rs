//! Strict protocol2/serial3 Call DATA, never original channel or spending custody.
use std::io;

use serde::{Deserialize, Serialize};

use super::super::control::{relative_path, HOST_CONTROL_FRAME_BYTES};
use super::HostGuestCallPolicy;

mod system;
pub use system::GuestSystemCallOffer;

// Protocol2 agrees with the existing typed Python InputLimits. Larger host
// maxima do not enlarge the fixed producer's accepted input schema.
const MAX_REQUEST_BYTES: u64 = 2 * 1024 * 1024;
const MAX_OUTPUT_TOKENS: u64 = 2048;

/// Non-success reply labels, never original call/accounting/cleanup facts.
/// Neither variant proves that no provider ran or that a hold may be released.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuestCallNoticeKind {
    Refused,
    Unknown,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCallOffer {
    protocol: u8,
    kind: CallKind,
    scope_id: String,
    sequence: u64,
    work: String,
    request_bytes: u64,
    output_tokens: u64,
    request_sha256: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum CallKind {
    GuestCall,
}

/// Immutable validated call labels matched to host policy and expected labels.
/// Clone copies data only. Neither a scope nor a digest authenticates the
/// original guest, request, Node hold, worker channel or dispatch permission.
#[derive(Clone)]
pub struct GuestCallOffer {
    scope_id: String,
    sequence: u64,
    work: String,
    request_bytes: u64,
    output_tokens: u64,
    request_sha256: String,
}

impl std::fmt::Debug for GuestCallOffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestCallOffer { private staged-call labels }")
    }
}

impl GuestCallOffer {
    /// Encode bounded non-success metadata from these validated data labels.
    /// This sends nothing and derives no unused/known/unknown budget fact.
    /// Successful provider bodies require a separate original protected path.
    pub fn notice_frame(&self, disposition: GuestCallNoticeKind) -> io::Result<Vec<u8>> {
        let payload = serde_json::to_vec(&serde_json::json!({
            "protocol": 2, "kind": "guest_call_notice", "scope_id": self.scope_id,
            "sequence": self.sequence, "disposition": disposition,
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

    pub fn scope_id(&self) -> &str {
        &self.scope_id
    }
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    pub fn work(&self) -> &str {
        &self.work
    }
    pub fn request_bytes(&self) -> u64 {
        self.request_bytes
    }
    pub fn output_tokens(&self) -> u64 {
        self.output_tokens
    }
    pub fn request_sha256(&self) -> &str {
        &self.request_sha256
    }
}

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "private guest call offer refused",
    )
}

impl HostGuestCallPolicy {
    /// Decode only a bounded JSON payload (excluding its length prefix).
    /// Expected labels are comparisons, not original-turn or replay proof.
    /// This opens no work/body, receives no channel, reserves no hold and
    /// grants no producer execution. Original custody and fresh gates remain.
    pub fn parse_call_offer(
        &self,
        expected_scope: &str,
        expected_sequence: u64,
        payload: &[u8],
    ) -> io::Result<GuestCallOffer> {
        parse_call_family(
            self.maximum(),
            expected_scope,
            expected_sequence,
            payload,
            2,
        )
    }

    pub(super) fn parse_serial_call_offer(
        &self,
        expected_scope: &str,
        expected_sequence: u64,
        payload: &[u8],
    ) -> io::Result<GuestCallOffer> {
        parse_call_family(
            self.maximum(),
            expected_scope,
            expected_sequence,
            payload,
            3,
        )
    }
}

fn parse_call_family(
    maximum: crate::HostBudgetLimits,
    expected_scope: &str,
    expected_sequence: u64,
    payload: &[u8],
    protocol: u8,
) -> io::Result<GuestCallOffer> {
    if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
        return Err(refused());
    }
    let value: WireCallOffer = serde_json::from_slice(payload).map_err(|_| refused())?;
    if value.protocol != protocol
        || !matches!(value.kind, CallKind::GuestCall)
        || value.scope_id != expected_scope
        || !(1..=256).contains(&value.scope_id.len())
        || !value
            .scope_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
        || value.sequence != expected_sequence
        || !(1..=i64::MAX as u64).contains(&value.sequence)
        || !(1..=MAX_REQUEST_BYTES).contains(&value.request_bytes)
        || value.request_bytes > maximum.request_bytes()
        || !(1..=MAX_OUTPUT_TOKENS).contains(&value.output_tokens)
        || Some(value.output_tokens) > maximum.dimensions().output_tokens
        || value.request_sha256.len() != 64
        || !value
            .request_sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(refused());
    }
    relative_path(&value.work)?;
    Ok(GuestCallOffer {
        scope_id: value.scope_id,
        sequence: value.sequence,
        work: value.work,
        request_bytes: value.request_bytes,
        output_tokens: value.output_tokens,
        request_sha256: value.request_sha256,
    })
}

#[cfg(test)]
mod tests;
