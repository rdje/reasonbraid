//! Independent prepared mailbox DATA codecs. No network/journal/owner methods.
//! Wire fields mirror the published private contract, not server implementation.
use reasonbraid_core::{
    AdministrativeReason, AgentRoleId, EventId, MailboxCommandId, MailboxReport, NodeId, RequestId,
    MAX_MAILBOX_REPORT_JSON_BYTES,
};
use serde::{Deserialize, Serialize};

mod correlation;
mod metadata;
pub use metadata::{
    MailboxWireCorrectionReceiptData, MailboxWireHistoricalEmptyData, MailboxWireInspectionData,
    MailboxWireMetadata, MailboxWireMetadataResult, MailboxWireRefusal,
    MailboxWireReportReceiptData, MailboxWireReportState, MAX_MAILBOX_WIRE_METADATA_JSON_BYTES,
};

mod original;
pub use original::{MailboxWireOriginalData, MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES};

/// Prepared DATA format only; the public channel remains8/7.
pub const PREPARED_MAILBOX_WIRE_VERSION: u32 = 9;
const MAX_WIRE_NODE_BYTES: usize = 128;
const MAX_WIRE_TOKEN_BYTES: usize = 256;
// Existing branded UUID displays: req_/evt_/mbc_ plus canonical36-byte UUID.
const ID_BYTES: usize = 4 + 36;
// Valid JSON budget templates use null for the separately counted object. Empty
// variable strings contribute their quotes here, then at most six bytes per
// decoded UTF-8 byte below. Positive i64 epoch uses its complete19-digit width.
const SESSION_FIXED: usize = br#"{"channel_version":9,"node_id":"","fencing_token":"","lease_epoch":9223372036854775807,"operation":null}"#.len() - 4;
const SESSION_BYTES: usize = SESSION_FIXED + 6 * (MAX_WIRE_NODE_BYTES + MAX_WIRE_TOKEN_BYTES);
// The conservative report discriminator is longer; both carry the same core report.
const REPORT_OPERATION: usize =
    br#"{"kind":"report_uncertain","event_id":"","report":null}"#.len() - 4 + ID_BYTES;
const CORRECTION_OPERATION: usize =
    br#"{"kind":"publish_saved","report_event_id":"","correction_id":"","reason":""}"#.len()
        + 2 * ID_BYTES
        + 6 * AdministrativeReason::MAX_BYTES;
// All five single-ID branches fit the longest kind/key combination. Its empty
// string quotes are already counted; canonical ID bytes do not need escaping.
const SELECTOR_OPERATION: usize = br#"{"kind":"inspect_command","command_id":""}"#.len() + ID_BYTES;
const REPORT_REQUEST: usize = SESSION_BYTES + REPORT_OPERATION + MAX_MAILBOX_REPORT_JSON_BYTES;
const CORRECTION_REQUEST: usize = SESSION_BYTES + CORRECTION_OPERATION;
const SELECTOR_REQUEST: usize = SESSION_BYTES + SELECTOR_OPERATION;
/// Complete finite request envelope, before serde; not a network/SDK limit.
pub const MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES: usize = {
    let other = if CORRECTION_REQUEST > SELECTOR_REQUEST {
        CORRECTION_REQUEST
    } else {
        SELECTOR_REQUEST
    };
    if REPORT_REQUEST > other {
        REPORT_REQUEST
    } else {
        other
    }
};
/// Unvalidated request fields; convert with MailboxWireRequest::new.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailboxWireRequestParts {
    pub channel_version: u32,
    pub node_id: String,
    pub fencing_token: String,
    pub lease_epoch: i64,
    pub operation: MailboxWireOperation,
}
/// Closed intent DATA; no selector provides tenant/Role/budget/producer permission.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MailboxWireOperation {
    Claim {
        request_id: RequestId,
    },
    Receipt {
        command_id: MailboxCommandId,
    },
    Report {
        event_id: EventId,
        report: MailboxReport,
    },
    ReportUncertain {
        event_id: EventId,
        report: MailboxReport,
    },
    InspectClaim {
        request_id: RequestId,
    },
    InspectCommand {
        command_id: MailboxCommandId,
    },
    CheckStart {
        command_id: MailboxCommandId,
    },
    PublishSaved {
        report_event_id: EventId,
        correction_id: EventId,
        reason: AdministrativeReason,
    },
}

/// Validated DATA only; no Deserialize implementation can bypass the byte gate.
/// Credentials and participant text are deliberately absent from Debug/errors.
#[derive(Clone, Serialize)]
#[serde(transparent)]
pub struct MailboxWireRequest(MailboxWireRequestParts);
impl MailboxWireRequest {
    pub fn from_json_slice(bytes: &[u8]) -> Result<Self, MailboxWireError> {
        if bytes.len() > MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES {
            return Err(MailboxWireError::TooLarge {
                bytes: bytes.len(),
                maximum: MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES,
            });
        }
        let parts: MailboxWireRequestParts = serde_json::from_slice(bytes).map_err(invalid_json)?;
        Self::new(parts)
    }

    /// Validate caller-supplied DATA; this authenticates no credential or owner.
    pub fn new(parts: MailboxWireRequestParts) -> Result<Self, MailboxWireError> {
        if parts.channel_version != PREPARED_MAILBOX_WIRE_VERSION {
            return Err(MailboxWireError::UnsupportedVersion);
        }
        if parts.lease_epoch <= 0
            || parts.node_id.len() > MAX_WIRE_NODE_BYTES
            || !(parts.node_id.parse::<NodeId>().is_ok()
                || parts.node_id.parse::<AgentRoleId>().is_ok())
            || parts.fencing_token.is_empty()
            || parts.fencing_token.len() > MAX_WIRE_TOKEN_BYTES
            || parts.fencing_token.contains('\0')
        {
            return Err(MailboxWireError::InvalidContext);
        }
        Ok(Self(parts))
    }
    /// Encode the validated whole envelope, keeping its finite allowance.
    pub fn to_json_vec(&self) -> Result<Vec<u8>, MailboxWireError> {
        let bytes = serde_json::to_vec(self).map_err(invalid_json)?;
        if bytes.len() > MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES {
            return Err(MailboxWireError::TooLarge {
                bytes: bytes.len(),
                maximum: MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES,
            });
        }
        Ok(bytes)
    }

    pub fn as_parts(&self) -> &MailboxWireRequestParts {
        &self.0
    }
    pub fn into_parts(self) -> MailboxWireRequestParts {
        self.0
    }
}

impl std::fmt::Debug for MailboxWireRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxWireRequest { validated DATA; credentials/content omitted }")
    }
}
fn invalid_json(error: serde_json::Error) -> MailboxWireError {
    MailboxWireError::InvalidData {
        line: error.line(),
        column: error.column(),
    }
}
/// Fixed diagnostics contain no credential, participant value or parser cause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailboxWireError {
    TooLarge { bytes: usize, maximum: usize },
    InvalidData { line: usize, column: usize },
    InvalidContext,
    UnsupportedVersion,
    InvalidMetadata,
    MismatchedResponse,
}
impl std::fmt::Display for MailboxWireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { bytes, maximum } => {
                write!(f, "mailbox DATA is {bytes} bytes; at most {maximum}")
            }
            Self::InvalidData { line, column } => {
                write!(f, "invalid mailbox DATA at line {line} column {column}")
            }
            Self::InvalidContext => f.write_str("invalid mailbox session DATA"),
            Self::UnsupportedVersion => f.write_str("mailbox DATA requires prepared version9"),
            Self::InvalidMetadata => f.write_str("invalid mailbox metadata structure"),
            Self::MismatchedResponse => {
                f.write_str("mailbox response DATA does not match request DATA")
            }
        }
    }
}
impl std::error::Error for MailboxWireError {}
#[cfg(test)]
mod tests;
