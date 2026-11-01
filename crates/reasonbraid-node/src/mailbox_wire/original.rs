//! Full original wire DATA, never an authenticated receive or producer owner.
use super::{invalid_json, MailboxWireError, ID_BYTES, PREPARED_MAILBOX_WIRE_VERSION};
use reasonbraid_core::{MailboxCommandData, RequestId, MAX_MAILBOX_COMMAND_JSON_BYTES};
use serde::{Deserialize, Serialize};

const FIXED: usize =
    br#"{"channel_version":9,"result":{"kind":"original","request_id":"","command":null}}"#.len()
        - 4
        + ID_BYTES;
/// Complete original response allowance, independently budgeted outside core DATA.
pub const MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES: usize = FIXED + MAX_MAILBOX_COMMAND_JSON_BYTES;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    channel_version: u32,
    result: Original,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Original {
    Original {
        request_id: RequestId,
        command: MailboxCommandData,
    },
}

/// Validated wire shape only. Decoding/copying this DATA proves no origin,
/// current caller, permission, policy, budget hold or original host custody.
#[derive(Clone, Serialize)]
#[serde(transparent)]
pub struct MailboxWireOriginalData(Frame);
impl MailboxWireOriginalData {
    /// Bound the complete input before serde. Historical/future command DATA
    /// remains representable; actual current eligibility is checked separately.
    pub fn from_json_slice(bytes: &[u8]) -> Result<Self, MailboxWireError> {
        if bytes.len() > MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES {
            return Err(MailboxWireError::TooLarge {
                bytes: bytes.len(),
                maximum: MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES,
            });
        }
        let frame: Frame = serde_json::from_slice(bytes).map_err(invalid_json)?;
        if frame.channel_version != PREPARED_MAILBOX_WIRE_VERSION {
            return Err(MailboxWireError::UnsupportedVersion);
        }
        Ok(Self(frame))
    }
    pub fn request_id(&self) -> RequestId {
        match &self.0.result {
            Original::Original { request_id, .. } => *request_id,
        }
    }
    pub fn command(&self) -> &MailboxCommandData {
        match &self.0.result {
            Original::Original { command, .. } => command,
        }
    }
    /// Consume the wrapper into the same non-owning DATA, never a receive event.
    pub fn into_parts(self) -> (RequestId, MailboxCommandData) {
        match self.0.result {
            Original::Original {
                request_id,
                command,
            } => (request_id, command),
        }
    }
}
impl std::fmt::Debug for MailboxWireOriginalData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxWireOriginalData { DATA; input content omitted }")
    }
}

#[cfg(test)]
mod tests;
