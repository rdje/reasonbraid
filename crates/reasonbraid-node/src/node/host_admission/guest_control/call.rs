//! Strict protocol2 staged-call data, never original channel or spending custody.
use std::io;

use serde::Deserialize;

use super::super::control::{relative_path, HOST_CONTROL_FRAME_BYTES};
use super::HostGuestCallPolicy;

// Protocol2 agrees with the existing typed Python InputLimits. Larger host
// maxima do not enlarge the fixed producer's accepted input schema.
const MAX_REQUEST_BYTES: u64 = 2 * 1024 * 1024;
const MAX_OUTPUT_TOKENS: u64 = 2048;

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
        if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(refused());
        }
        let value: WireCallOffer = serde_json::from_slice(payload).map_err(|_| refused())?;
        if value.protocol != 2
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
            || value.request_bytes > self.maximum().request_bytes()
            || !(1..=MAX_OUTPUT_TOKENS).contains(&value.output_tokens)
            || Some(value.output_tokens) > self.maximum().dimensions().output_tokens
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
}

#[cfg(test)]
mod tests;
