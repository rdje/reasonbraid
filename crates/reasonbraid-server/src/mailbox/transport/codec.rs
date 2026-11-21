//! Closed prepared9 envelope budgets, outside the core command/report payload.
//! HTTP must bound its incoming buffer before invoking this slice decoder.
use crate::mailbox::claim::PREPARED_CHANNEL_VERSION;
use reasonbraid_core::{
    AdministrativeReason, EventId, MailboxCommandData, MailboxCommandId, MailboxReport, RequestId,
    MAX_MAILBOX_COMMAND_JSON_BYTES, MAX_MAILBOX_REPORT_JSON_BYTES,
};
use serde::{Deserialize, Serialize};

pub(crate) const VERSION: u32 = PREPARED_CHANNEL_VERSION as u32;
pub(crate) const MAX_NODE_BYTES: usize = 128;
pub(crate) const MAX_TOKEN_BYTES: usize = 256;
// Existing branded UUID displays: req_/evt_/mbc_ plus canonical36-byte UUID.
const ID_BYTES: usize = 4 + 36;
// Valid JSON budget templates use null for the separately counted object. Empty
// variable strings contribute their quotes here, then at most six bytes per
// decoded UTF-8 byte below. Positive i64 epoch uses its complete19-digit width.
const SESSION_FIXED: usize = br#"{"channel_version":9,"node_id":"","fencing_token":"","lease_epoch":9223372036854775807,"operation":null}"#.len() - 4;
const SESSION_BYTES: usize = SESSION_FIXED + 6 * (MAX_NODE_BYTES + MAX_TOKEN_BYTES);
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
pub(crate) const MAX_REQUEST_JSON_BYTES: usize = {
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
const ORIGINAL_FIXED: usize =
    br#"{"channel_version":9,"result":{"kind":"original","request_id":"","command":null}}"#.len()
        - 4
        + ID_BYTES;
pub(crate) const MAX_ORIGINAL_JSON_BYTES: usize = ORIGINAL_FIXED + MAX_MAILBOX_COMMAND_JSON_BYTES;

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Parts {
    pub channel_version: u32,
    pub node_id: String,
    pub fencing_token: String,
    pub lease_epoch: i64,
    pub operation: Operation,
}
#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(rename = "MailboxOperation"))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Operation {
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
        #[cfg_attr(test, schemars(schema_with = "request_schema::reason_schema"))]
        reason: AdministrativeReason,
    },
}

/// Validated DATA only; no Deserialize implementation can bypass the byte gate.
/// Credentials and participant text are deliberately absent from Debug/errors.
#[derive(Clone, Serialize)]
#[serde(transparent)]
pub(crate) struct Request(Parts);
impl Request {
    pub(crate) fn from_json_slice(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_REQUEST_JSON_BYTES {
            return Err(Error::TooLarge {
                bytes: bytes.len(),
                maximum: MAX_REQUEST_JSON_BYTES,
            });
        }
        let parts: Parts = serde_json::from_slice(bytes).map_err(invalid_json)?;
        if parts.channel_version != VERSION {
            return Err(Error::UnsupportedVersion);
        }
        if parts.lease_epoch <= 0
            || parts.node_id.len() > MAX_NODE_BYTES
            || !crate::node_channel::is_valid_node_identity(&parts.node_id)
            || parts.fencing_token.is_empty()
            || parts.fencing_token.len() > MAX_TOKEN_BYTES
            || parts.fencing_token.contains('\0')
        {
            return Err(Error::InvalidContext);
        }
        Ok(Self(parts))
    }
    pub(crate) fn as_parts(&self) -> &Parts {
        &self.0
    }
    pub(crate) fn into_parts(self) -> Parts {
        self.0
    }
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(rename = "MailboxOriginalResponse"))]
#[serde(deny_unknown_fields)]
pub(crate) struct Original {
    pub channel_version: u32,
    pub result: OriginalResult,
}
#[derive(Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(rename = "MailboxOriginalResult"))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum OriginalResult {
    Original {
        request_id: RequestId,
        command: MailboxCommandData,
    },
}
impl Original {
    pub(crate) fn from_json_slice(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_ORIGINAL_JSON_BYTES {
            return Err(Error::TooLarge {
                bytes: bytes.len(),
                maximum: MAX_ORIGINAL_JSON_BYTES,
            });
        }
        let value: Self = serde_json::from_slice(bytes).map_err(invalid_json)?;
        if value.channel_version != VERSION {
            return Err(Error::UnsupportedVersion);
        }
        Ok(value)
    }
}
/// Encoding DATA does not prove original exposure. The dispatcher must call
/// this only on the creating service's Original branch, never a replay read.
pub(crate) fn encode_original(
    request_id: RequestId,
    command: MailboxCommandData,
) -> Result<Vec<u8>, Error> {
    let encoded = serde_json::to_vec(&Original {
        channel_version: VERSION,
        result: OriginalResult::Original {
            request_id,
            command,
        },
    })
    .map_err(invalid_json)?;
    if encoded.len() > MAX_ORIGINAL_JSON_BYTES {
        return Err(Error::TooLarge {
            bytes: encoded.len(),
            maximum: MAX_ORIGINAL_JSON_BYTES,
        });
    }
    Ok(encoded)
}
fn invalid_json(error: serde_json::Error) -> Error {
    Error::InvalidData {
        line: error.line(),
        column: error.column(),
    }
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Error {
    TooLarge { bytes: usize, maximum: usize },
    InvalidData { line: usize, column: usize },
    InvalidContext,
    UnsupportedVersion,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { bytes, maximum } => {
                write!(f, "mailbox envelope is {bytes} bytes; at most {maximum}")
            }
            Self::InvalidData { line, column } => {
                write!(f, "invalid mailbox envelope at line {line} column {column}")
            }
            Self::InvalidContext => f.write_str("invalid mailbox session data"),
            Self::UnsupportedVersion => f.write_str("mailbox envelope requires prepared channel9"),
        }
    }
}
impl std::error::Error for Error {}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) mod request_schema;
