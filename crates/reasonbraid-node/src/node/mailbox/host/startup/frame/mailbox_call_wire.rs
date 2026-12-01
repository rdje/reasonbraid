//! Closed protocol5 Call labels compared with the original, never a receive.
use super::{Host, PreparedMailboxHostStartup, Startup};
use crate::{MailboxHostError, HOST_CONTROL_FRAME_BYTES, MAX_MAILBOX_SOURCE_REQUEST_BYTES};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// Untrusted bounded labels only. No original received Call or file custody.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailboxStartupCallData {
    protocol: u8,
    kind: CallKind,
    scope_id: String,
    sequence: u64,
    work: String,
    request_bytes: u64,
    output_tokens: u64,
    request_sha256: String,
    input_sha256: String,
}
#[derive(Deserialize)]
#[serde(try_from = "String")]
enum CallKind {
    Mailbox,
}
impl TryFrom<String> for CallKind {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value == "guest_mailbox_call" {
            Ok(Self::Mailbox)
        } else {
            Err("literal guest_mailbox_call string required")
        }
    }
}
impl std::fmt::Debug for MailboxStartupCallData {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("MailboxStartupCallData { untrusted labels; no received Call }")
    }
}
impl MailboxStartupCallData {
    /// Bounded captured labels only. Never reconstruct an original Call/source
    /// from this value; source encoders preserve the actual protocol/kind too.
    pub(in crate::node) fn source_labels(&self) -> Result<serde_json::Value, MailboxHostError> {
        let CallKind::Mailbox = &self.kind;
        if self.protocol != 5
            || self.scope_id.is_empty()
            || self.scope_id.len() > 256
            || !self
                .scope_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            || !(1..=8).contains(&self.sequence)
            || !(1..=MAX_MAILBOX_SOURCE_REQUEST_BYTES as u64).contains(&self.request_bytes)
            || !(1..=2048).contains(&self.output_tokens)
            || !digest_label(&self.request_sha256)
            || !digest_label(&self.input_sha256)
        {
            return Err(MailboxHostError::StartupData);
        }
        crate::configuration_path::relative(&self.work)
            .map_err(|_| MailboxHostError::StartupData)?;
        Ok(
            serde_json::json!({"protocol":self.protocol,"kind":"guest_mailbox_call",
            "scope_id":self.scope_id,"sequence":self.sequence,"work":self.work,
            "request_bytes":self.request_bytes,"output_tokens":self.output_tokens,
            "request_sha256":self.request_sha256,"input_sha256":self.input_sha256}),
        )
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
    pub fn input_sha256(&self) -> &str {
        &self.input_sha256
    }
}
fn digest_label(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
impl Startup {
    pub(in crate::node::mailbox::host::startup) async fn parse_call_offer(
        self: &Arc<Self>,
        host: &Host,
        expected_sequence: u64,
        payload: &[u8],
    ) -> Result<MailboxStartupCallData, MailboxHostError> {
        self.check_prepared(host).await?;
        let context = &host.context;
        if !(1..=context.hold.held.calls.min(8)).contains(&expected_sequence)
            || payload.is_empty()
            || payload.len() > HOST_CONTROL_FRAME_BYTES
        {
            return Err(MailboxHostError::StartupData);
        }
        let data: MailboxStartupCallData =
            serde_json::from_slice(payload).map_err(|_| MailboxHostError::StartupData)?;
        let CallKind::Mailbox = data.kind;
        if data.protocol != 5
            || data.scope_id != context.scope
            || data.sequence != expected_sequence
            || !(1..=MAX_MAILBOX_SOURCE_REQUEST_BYTES as u64).contains(&data.request_bytes)
            || !(1..=context.hold.held.output_tokens.min(2048)).contains(&data.output_tokens)
            || !digest_label(&data.request_sha256)
            || !digest_label(&data.input_sha256)
            || data.input_sha256 != format!("{:x}", Sha256::digest(context.run.encoded_payload()))
        {
            return Err(MailboxHostError::StartupData);
        }
        crate::configuration_path::relative(&data.work)
            .map_err(|_| MailboxHostError::StartupData)?;
        self.check_prepared(host).await?;
        Ok(data)
    }
}

impl PreparedMailboxHostStartup {
    /// Parse supplied DATA against this original's scope/full input/caps/current
    /// gates. This performs no native receive, once claim, file open or dispatch.
    pub async fn parse_call_offer(
        &self,
        expected_sequence: u64,
        payload: &[u8],
    ) -> Result<MailboxStartupCallData, MailboxHostError> {
        self.startup
            .parse_call_offer(&self.host, expected_sequence, payload)
            .await
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::assert_original_call_wire;
