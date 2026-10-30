//! Finite prepared command/report byte readers, before serde allocation.
//!
//! The analytical bound covers compact canonical producer JSON for every valid
//! decoded value. Whitespace/alternative escaped spellings consume the same
//! finite allowance. Future transport wrappers must budget their own overhead.

use serde::de::DeserializeOwned;

use super::{
    MailboxCommandData, MailboxReport, MAX_MAILBOX_BODY_BYTES, MAX_MAILBOX_REFERENCE_BYTES,
};

// Command: 41 fields in 8 objects, 17 string values. Keys are fixed ASCII;
// canonical UUIDs and UTC instants need no escaping. Punctuation includes key/
// value quotes, colons, commas and braces. Numeric widths include twelve u64
// resources, policy u64, positive i64 epoch and three u32 depth/slot values.
const COMMAND_FIXED_JSON_BYTES: usize = 431 + 206 + 242 + 6 * 33 + 309 + 15;

/// Complete prepared command JSON allowance. Every body/reference UTF-8 byte
/// needs at most six JSON bytes. Fixed metadata is independently budgeted above.
/// This is not a current channel or SDK/profile limit.
pub const MAX_MAILBOX_COMMAND_JSON_BYTES: usize =
    6 * (MAX_MAILBOX_BODY_BYTES + 3 * MAX_MAILBOX_REFERENCE_BYTES) + COMMAND_FIXED_JSON_BYTES;

// Answer: ten fields in three objects; raw key bytes90, punctuation51,
// command/attempt UUID strings81, four u64 counts80, status "answer"6.
const REPORT_ANSWER_JSON_BYTES: usize = 6 * MAX_MAILBOX_BODY_BYTES + 90 + 51 + 81 + 80 + 6;
// Without answer text: the reason key adds two bytes, with conservative longest
// status15 and reason23. Optional absent/null usage/counts cannot enlarge this.
const REPORT_OTHER_JSON_BYTES: usize = 92 + 51 + 81 + 80 + 15 + 23;

/// Complete prepared report JSON allowance, including the full valid answer.
/// Usage values remain assertions; parsing them authenticates no measurement.
pub const MAX_MAILBOX_REPORT_JSON_BYTES: usize =
    if REPORT_ANSWER_JSON_BYTES > REPORT_OTHER_JSON_BYTES {
        REPORT_ANSWER_JSON_BYTES
    } else {
        REPORT_OTHER_JSON_BYTES
    };

impl MailboxCommandData {
    /// Check the complete encoded byte allowance BEFORE deserializing. Generic
    /// serde still validates decoded fields but does not supply this byte cap.
    /// Transport must also bound its incoming buffer/framing before allocation.
    pub fn from_json_slice(bytes: &[u8]) -> Result<Self, MailboxJsonError> {
        decode(bytes, MAX_MAILBOX_COMMAND_JSON_BYTES)
    }
}

impl MailboxReport {
    /// Bound encoded bytes before decoding, retaining strict fields/counts/body
    /// checks. No reply, execution owner, receipt or charge is created by parsing.
    pub fn from_json_slice(bytes: &[u8]) -> Result<Self, MailboxJsonError> {
        decode(bytes, MAX_MAILBOX_REPORT_JSON_BYTES)
    }
}

fn decode<T: DeserializeOwned>(bytes: &[u8], maximum: usize) -> Result<T, MailboxJsonError> {
    if bytes.len() > maximum {
        return Err(MailboxJsonError::TooLarge {
            bytes: bytes.len(),
            maximum,
        });
    }
    serde_json::from_slice(bytes).map_err(|error| MailboxJsonError::InvalidData {
        line: error.line(),
        column: error.column(),
    })
}

/// Sanitized parser failures. Retain only byte counts or line/column positions,
/// never serde's participant-controlled invalid value/field text or source chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailboxJsonError {
    TooLarge { bytes: usize, maximum: usize },
    InvalidData { line: usize, column: usize },
}

impl std::fmt::Display for MailboxJsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { bytes, maximum } => {
                write!(f, "mailbox JSON is {bytes} bytes; at most {maximum}")
            }
            Self::InvalidData { line, column } => {
                write!(
                    f,
                    "invalid mailbox JSON data at line {line} column {column}"
                )
            }
        }
    }
}

impl std::error::Error for MailboxJsonError {}

#[cfg(test)]
mod tests;
