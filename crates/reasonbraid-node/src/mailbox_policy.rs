//! Bounded independent local policy DATA, not admission or profile qualification.
use std::num::NonZeroU32;

use reasonbraid_core::{
    AgentRoleId, MailboxInputMessage, MailboxLimits, MailboxMessageKind, TenantId,
    MAX_MAILBOX_BODY_BYTES,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Complete encoded operator JSON cap, checked before serde allocation.
pub const MAX_MAILBOX_POLICY_JSON_BYTES: usize = 8192;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxPolicyError;
impl std::fmt::Display for MailboxPolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid bounded mailbox policy data")
    }
}
impl std::error::Error for MailboxPolicyError {}

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    version: u8,
    enabled: bool,
    disclose_full_input: bool,
    tenant_id: TenantId,
    recipient_role: AgentRoleId,
    allowed_senders: Vec<AgentRoleId>,
    allowed_kinds: Vec<MailboxMessageKind>,
    runtime_profile: String,
    provider_profile: String,
    max_input_bytes: NonZeroU32,
    max_answer_bytes: NonZeroU32,
    limits: MailboxLimits,
}

/// Cloneable local restrictions. Names and digest do not authenticate a file,
/// current role/session, installed profile or original producer. Parsing opens
/// nothing and never converts a mailbox body to a contribution WorkItem.
#[derive(Clone, PartialEq, Eq)]
pub struct MailboxPolicy {
    data: Data,
    digest: [u8; 32],
    encoded: Vec<u8>,
}
impl std::fmt::Debug for MailboxPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxPolicy { local restriction DATA }")
    }
}
fn distinct<T: PartialEq>(items: &[T], maximum: usize) -> bool {
    !items.is_empty()
        && items.len() <= maximum
        && items
            .iter()
            .enumerate()
            .all(|(i, item)| !items[..i].contains(item))
}

impl MailboxPolicy {
    /// Fresh protected optional repository-local operator DATA. Only NotFound
    /// means absent/disabled; invalid or untrusted sources return an error. Each
    /// call reopens and checks the actual file. It does not open named profiles
    /// or create a continuing attestation, producer owner or current permission.
    /// Protected filesystem loading is supported only on macOS/Linux.
    pub fn load_optional(relative: &str) -> std::io::Result<Option<Self>> {
        let bytes = match crate::configuration_file::read(relative, MAX_MAILBOX_POLICY_JSON_BYTES) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        Self::parse(&bytes)
            .map(Some)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
    }
    /// Decode closed version1 JSON and structurally valid finite core limits.
    /// No actual clock, headroom, protected file, profile or authority is checked.
    pub fn parse(bytes: &[u8]) -> Result<Self, MailboxPolicyError> {
        if bytes.is_empty() || bytes.len() > MAX_MAILBOX_POLICY_JSON_BYTES {
            return Err(MailboxPolicyError);
        }
        let data: Data = serde_json::from_slice(bytes).map_err(|_| MailboxPolicyError)?;
        if data.version != 1
            || !distinct(&data.allowed_senders, 32)
            || !distinct(&data.allowed_kinds, 5)
            || data.max_input_bytes.get() as usize > MAX_MAILBOX_BODY_BYTES
            || data.max_answer_bytes.get() as usize > MAX_MAILBOX_BODY_BYTES
        {
            return Err(MailboxPolicyError);
        }
        crate::configuration_path::relative(&data.runtime_profile)
            .map_err(|_| MailboxPolicyError)?;
        crate::configuration_path::relative(&data.provider_profile)
            .map_err(|_| MailboxPolicyError)?;
        Ok(Self {
            data,
            digest: Sha256::digest(bytes).into(),
            encoded: bytes.to_vec(),
        })
    }

    /// Correlation digest of the exact complete JSON bytes, including whitespace.
    /// Matching it does not attest local provenance, permission or remaining money.
    pub(crate) fn encoded(&self) -> &[u8] {
        &self.encoded
    }

    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn enabled(&self) -> bool {
        self.data.enabled
    }
    pub fn discloses_full_input(&self) -> bool {
        self.data.disclose_full_input
    }
    pub fn tenant_id(&self) -> TenantId {
        self.data.tenant_id
    }
    pub fn recipient_role(&self) -> AgentRoleId {
        self.data.recipient_role
    }
    pub fn allowed_senders(&self) -> &[AgentRoleId] {
        &self.data.allowed_senders
    }
    pub fn allowed_kinds(&self) -> &[MailboxMessageKind] {
        &self.data.allowed_kinds
    }
    /// Canonical relative operator-selected name only; no file is opened here.
    pub fn runtime_profile(&self) -> &str {
        &self.data.runtime_profile
    }
    /// Canonical relative operator-selected name only; no file is opened here.
    pub fn provider_profile(&self) -> &str {
        &self.data.provider_profile
    }
    pub fn max_input_bytes(&self) -> u32 {
        self.data.max_input_bytes.get()
    }
    pub fn max_answer_bytes(&self) -> u32 {
        self.data.max_answer_bytes.get()
    }
    /// Local-clock finite restrictions, not an installed/held central root.
    pub fn limits(&self) -> &MailboxLimits {
        &self.data.limits
    }

    /// Only membership/disclosure/body-cap DATA comparison. True establishes no
    /// current clock/credential/lease/root/depth/headroom/profile capability or
    /// original custody. Later actual Node admission must enforce those gates.
    pub fn matches_input_data(&self, input: &MailboxInputMessage) -> bool {
        let input = input.as_parts();
        self.data.enabled
            && self.data.disclose_full_input
            && input.tenant_id == self.data.tenant_id
            && input.recipient_role == self.data.recipient_role
            && self.data.allowed_senders.contains(&input.sender_role)
            && self.data.allowed_kinds.contains(&input.kind)
            && input.body.as_str().len() <= self.data.max_input_bytes.get() as usize
    }
}

#[cfg(test)]
mod tests;
