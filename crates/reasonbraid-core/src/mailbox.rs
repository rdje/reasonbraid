//! Prepared mailbox input data, separate from thread work and channel activation.
//!
//! These types validate data shape and storage-compatible text. They do not
//! authenticate a sender, establish tenant membership, reserve a budget, create
//! an execution owner or prove that a message is still eligible for handling.
//! The server must derive those facts from the original message and current
//! workload binding. Channel 8 and its thread-work vocabulary are unchanged.
//! Byte bounds constrain accepted values; the complete transport envelope's
//! pre-decode size limit is a separate integration requirement.

use std::borrow::Cow;
use std::fmt;

use chrono::{DateTime, Utc};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize};

use crate::{AgentRoleId, TenantId};

mod codec;
pub use codec::{MailboxJsonError, MAX_MAILBOX_COMMAND_JSON_BYTES, MAX_MAILBOX_REPORT_JSON_BYTES};

mod command;
pub use command::{
    MailboxCommandData, MailboxCommandError, MailboxCommandParts, MailboxReservationParts,
    MailboxRootParts,
};

mod handling;
pub use handling::{
    MailboxAccountingDecision, MailboxHandlingState, MailboxHandlingTransition,
    MailboxNoReplyReason,
};

mod limits;
pub use limits::{MailboxLimitError, MailboxLimits, MailboxLimitsParts, MailboxResources};

mod report;
pub use report::{
    MailboxFailureReason, MailboxNonpublishableReason, MailboxOutcome, MailboxReport,
    MailboxUnknownReason, MailboxUsage,
};

mod text;
pub use text::{
    MailboxBody, MailboxMessageRef, MAX_MAILBOX_BODY_BYTES, MAX_MAILBOX_REFERENCE_BYTES,
};

/// An ordinary message kind eligible for the initial role-to-role input shape.
/// An invitation is a notice and is deliberately absent from this vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MailboxMessageKind {
    Question,
    BugReport,
    FeatureRequest,
    Reply,
    Other,
}

/// Named construction fields for [`MailboxInputMessage`].
///
/// Scalar types enforce their own bounds. This intermediate object does not
/// enforce the relationship between dates or the reply target: convert it with
/// [`MailboxInputMessage::try_from`] before using it as a validated input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MailboxMessageParts {
    pub tenant_id: TenantId,
    /// The exact existing `role_messages` key, never a normalized UUID spelling.
    pub message_id: MailboxMessageRef,
    /// A person has no role mailbox to receive an automatic reply. This initial
    /// data shape therefore accepts role senders only.
    pub sender_role: AgentRoleId,
    pub recipient_role: AgentRoleId,
    pub kind: MailboxMessageKind,
    /// Opaque participant content, never runtime configuration or authority.
    pub body: MailboxBody,
    /// Required for `reply`; visibility of this target remains a server check.
    #[serde(default)]
    pub reply_to: Option<MailboxMessageRef>,
    pub created_at: DateTime<Utc>,
    /// Must follow creation. Comparing it with a live server clock is a separate
    /// admission check; expired metadata remains representable for recovery.
    pub expires_at: DateTime<Utc>,
}

/// Structurally validated, immutable input DATA for future mailbox work.
///
/// This is not the current REST delivery object or a thread [`crate::WorkItem`].
/// It contains no lease, dispatch, reservation, provider or runtime selector.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct MailboxInputMessage(MailboxMessageParts);

impl TryFrom<MailboxMessageParts> for MailboxInputMessage {
    type Error = MailboxDataError;

    fn try_from(parts: MailboxMessageParts) -> Result<Self, Self::Error> {
        if parts.expires_at <= parts.created_at {
            return Err(MailboxDataError::InvalidWindow);
        }
        if parts.kind == MailboxMessageKind::Reply && parts.reply_to.is_none() {
            return Err(MailboxDataError::ReplyTargetRequired);
        }
        Ok(Self(parts))
    }
}

impl MailboxInputMessage {
    /// Borrow the original data. No mutable access bypasses window validation.
    pub fn as_parts(&self) -> &MailboxMessageParts {
        &self.0
    }

    /// Recover the named data fields, consuming this validated wrapper.
    pub fn into_parts(self) -> MailboxMessageParts {
        self.0
    }
}

impl<'de> Deserialize<'de> for MailboxInputMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        MailboxMessageParts::deserialize(deserializer)?
            .try_into()
            .map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for MailboxInputMessage {
    fn schema_name() -> Cow<'static, str> {
        "MailboxInputMessage".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        MailboxMessageParts::json_schema(generator)
    }
}

/// A data-validation failure, without echoing participant text or reference data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailboxDataError {
    Empty {
        field: &'static str,
    },
    TooLarge {
        field: &'static str,
        bytes: usize,
        maximum: usize,
    },
    ContainsNul {
        field: &'static str,
    },
    InvalidWindow,
    ReplyTargetRequired,
}

impl fmt::Display for MailboxDataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty { field } => write!(f, "{field} must not be empty"),
            Self::TooLarge {
                field,
                bytes,
                maximum,
            } => write!(f, "{field} is {bytes} UTF-8 bytes; at most {maximum}"),
            Self::ContainsNul { field } => write!(f, "{field} must not contain U+0000"),
            Self::InvalidWindow => write!(f, "message expiry must follow creation"),
            Self::ReplyTargetRequired => write!(f, "a reply must name reply_to"),
        }
    }
}

impl std::error::Error for MailboxDataError {}

#[cfg(test)]
mod tests;
