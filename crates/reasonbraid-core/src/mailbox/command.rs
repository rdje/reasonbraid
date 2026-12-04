//! Full prepared command DATA, not an authenticated delivery or dispatch permit.

use std::borrow::Cow;
use std::num::NonZeroU64;

use chrono::{DateTime, Utc};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize};

use crate::{AuthorizationRecordId, MailboxCommandId, MailboxReservationId};

use super::{
    MailboxInputMessage, MailboxLimitError, MailboxLimits, MailboxMessageKind, MailboxMessageRef,
    MailboxResources,
};

/// Named original root data. Existence and inheritance are ledger facts, not
/// properties a message or parsed value can establish. Validated as part of
/// [`MailboxCommandData`], including the relationship with its original input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MailboxRootParts {
    pub root_message_id: MailboxMessageRef,
    pub input_depth: u32,
    pub limits: MailboxLimits,
}

/// Named central reservation data, validated as part of [`MailboxCommandData`].
/// An identifier and finite amount do not prove that the actual ledger holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MailboxReservationParts {
    pub reservation_id: MailboxReservationId,
    pub held: MailboxResources,
    #[serde(with = "crate::utc_timestamp::chrono_fields")]
    #[schemars(with = "crate::UtcTimestamp")]
    pub issued_at: DateTime<Utc>,
    #[serde(with = "crate::utc_timestamp::chrono_fields")]
    #[schemars(with = "crate::UtcTimestamp")]
    pub expires_at: DateTime<Utc>,
}

/// Named construction fields, not yet cross-part-validated command data.
/// No runtime, provider, path, credential or thread selector belongs here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MailboxCommandParts {
    pub command_id: MailboxCommandId,
    pub input: MailboxInputMessage,
    pub root: MailboxRootParts,
    pub reservation: MailboxReservationParts,
    /// Server recipient allocation/handling policy version captured at claim.
    /// The node must independently check its actual protected local policy.
    pub policy_version: NonZeroU64,
    /// Original claim admission audit reference, never a future send grant.
    pub authorization_id: AuthorizationRecordId,
    /// Original issuing lease epoch. Authenticated node identity and current
    /// fencing proof stay in channel/server context, not this payload.
    #[schemars(range(min = 1))]
    pub lease_epoch: i64,
}

/// Immutable prepared command with structurally coherent source/root/hold data.
///
/// This preserves the original command's data for later authenticated delivery,
/// not a thread WorkItem. Actual source, root, reservation, policy, authorization
/// and lease bindings must be loaded/verified under the server's guarded ledger.
/// Finite decoded fields are not a pre-decode size guarantee; that boundary is
/// implemented separately before any transport/profile activation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct MailboxCommandData(MailboxCommandParts);

impl TryFrom<MailboxCommandParts> for MailboxCommandData {
    type Error = MailboxCommandError;

    fn try_from(parts: MailboxCommandParts) -> Result<Self, Self::Error> {
        if parts.lease_epoch <= 0 {
            return Err(MailboxCommandError::InvalidLeaseEpoch);
        }
        let input = parts.input.as_parts();
        let root = &parts.root;
        let limits = root.limits.as_parts();
        if (root.input_depth == 0) != (root.root_message_id == input.message_id) {
            return Err(MailboxCommandError::InvalidRoot);
        }
        if root.input_depth > 0 && input.kind != MailboxMessageKind::Reply {
            return Err(MailboxCommandError::InvalidReplyInput);
        }
        root.limits
            .next_reply_depth(root.input_depth)
            .map_err(MailboxCommandError::Limits)?;
        let reservation = &parts.reservation;
        if reservation.held.calls == 0 {
            return Err(MailboxCommandError::Limits(MailboxLimitError::NoCall));
        }
        if reservation.held.wall_clock_seconds == 0 {
            return Err(MailboxCommandError::Limits(MailboxLimitError::NoWallTime));
        }
        if !limits.per_attempt.covers(&reservation.held) {
            return Err(MailboxCommandError::ReservationTooLarge);
        }
        if reservation.expires_at <= reservation.issued_at {
            return Err(MailboxCommandError::InvalidReservationWindow);
        }
        if reservation.issued_at < input.created_at || reservation.expires_at > input.expires_at {
            return Err(MailboxCommandError::OutsideInputWindow);
        }
        if reservation.issued_at < limits.issued_at || reservation.expires_at > limits.expires_at {
            return Err(MailboxCommandError::OutsideLimitsWindow);
        }
        Ok(Self(parts))
    }
}

impl MailboxCommandData {
    pub fn as_parts(&self) -> &MailboxCommandParts {
        &self.0
    }

    pub fn into_parts(self) -> MailboxCommandParts {
        self.0
    }
}

impl<'de> Deserialize<'de> for MailboxCommandData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        MailboxCommandParts::deserialize(deserializer)?
            .try_into()
            .map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for MailboxCommandData {
    fn schema_name() -> Cow<'static, str> {
        "MailboxCommandData".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        MailboxCommandParts::json_schema(generator)
    }
}

/// A cross-part data failure without participant text or credential values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailboxCommandError {
    InvalidLeaseEpoch,
    InvalidRoot,
    InvalidReplyInput,
    Limits(MailboxLimitError),
    ReservationTooLarge,
    InvalidReservationWindow,
    OutsideInputWindow,
    OutsideLimitsWindow,
}

impl std::fmt::Display for MailboxCommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidLeaseEpoch => f.write_str("mailbox original lease epoch must be positive"),
            Self::InvalidRoot => f.write_str("mailbox depth and original root message disagree"),
            Self::InvalidReplyInput => f.write_str("inherited mailbox input must be a reply"),
            Self::Limits(error) => write!(f, "{error}"),
            Self::ReservationTooLarge => {
                f.write_str("mailbox reservation exceeds its attempt ceiling")
            }
            Self::InvalidReservationWindow => {
                f.write_str("mailbox reservation expiry must follow issuance")
            }
            Self::OutsideInputWindow => {
                f.write_str("mailbox reservation is outside its input window")
            }
            Self::OutsideLimitsWindow => {
                f.write_str("mailbox reservation is outside its root limits window")
            }
        }
    }
}

impl std::error::Error for MailboxCommandError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Limits(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
