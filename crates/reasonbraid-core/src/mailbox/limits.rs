//! Prepared finite limits, not installed policy or a reservation ledger.

use std::borrow::Cow;
use std::num::NonZeroU32;

use chrono::{DateTime, Utc};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize};

use crate::BudgetDimensions;

/// Explicit finite ceilings in every metered mailbox resource dimension.
/// All fields are required. Zero is a hard ceiling, never unknown or unlimited.
/// Reported usage has its own optional-count type and must not use this shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MailboxResources {
    pub calls: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub wall_clock_seconds: u64,
}

impl MailboxResources {
    /// Preserve every explicit dimension for shared checked ledger arithmetic.
    pub fn dimensions(self) -> BudgetDimensions {
        BudgetDimensions {
            calls: Some(self.calls),
            input_tokens: Some(self.input_tokens),
            output_tokens: Some(self.output_tokens),
            wall_clock_seconds: Some(self.wall_clock_seconds),
        }
    }

    /// Reuse the existing fail-closed resource coverage rule.
    pub fn covers(&self, requested: &Self) -> bool {
        self.dimensions().covers(&requested.dimensions())
    }
}

impl TryFrom<BudgetDimensions> for MailboxResources {
    type Error = MailboxLimitError;

    fn try_from(value: BudgetDimensions) -> Result<Self, Self::Error> {
        let required = |value: Option<u64>, dimension| {
            value.ok_or(MailboxLimitError::MissingDimension { dimension })
        };
        Ok(Self {
            calls: required(value.calls, "calls")?,
            input_tokens: required(value.input_tokens, "input_tokens")?,
            output_tokens: required(value.output_tokens, "output_tokens")?,
            wall_clock_seconds: required(value.wall_clock_seconds, "wall_clock_seconds")?,
        })
    }
}

/// Named construction fields for [`MailboxLimits`]. Scalar bounds are enforced
/// here; convert to the immutable wrapper for root/attempt/window relationships.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MailboxLimitsParts {
    pub per_attempt: MailboxResources,
    /// Complete aggregate root ceiling, including applicable unknown holds.
    pub per_root: MailboxResources,
    /// Root input has depth zero. A reply increments depth by one; zero permits
    /// no automatic reply. A reply must never choose a new root to reset this.
    pub max_reply_depth: u32,
    pub max_concurrent: NonZeroU32,
    /// Window instants are in the issuing authority's clock domain.
    pub issued_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Immutable, structurally valid prepared mailbox limits.
///
/// Validity proves no installed policy, authorization, remaining headroom or
/// actual clock/count observation. Server and local ledgers must enforce their
/// own limits atomically; unknown holds remain counted past the dispatch window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct MailboxLimits(MailboxLimitsParts);

impl TryFrom<MailboxLimitsParts> for MailboxLimits {
    type Error = MailboxLimitError;

    fn try_from(parts: MailboxLimitsParts) -> Result<Self, Self::Error> {
        if parts.per_attempt.calls == 0 {
            return Err(MailboxLimitError::NoCall);
        }
        if parts.per_attempt.wall_clock_seconds == 0 {
            return Err(MailboxLimitError::NoWallTime);
        }
        if !parts.per_root.covers(&parts.per_attempt) {
            return Err(MailboxLimitError::RootTooSmall);
        }
        if parts.expires_at <= parts.issued_at {
            return Err(MailboxLimitError::InvalidWindow);
        }
        Ok(Self(parts))
    }
}

impl MailboxLimits {
    pub fn as_parts(&self) -> &MailboxLimitsParts {
        &self.0
    }

    pub fn into_parts(self) -> MailboxLimitsParts {
        self.0
    }

    /// Check only the window against an instant in the issuing clock domain.
    /// This neither reserves headroom nor refunds a potentially consumed hold.
    pub fn applicable_at(&self, now: DateTime<Utc>) -> Result<(), MailboxLimitError> {
        if now < self.0.issued_at {
            return Err(MailboxLimitError::NotYetIssued);
        }
        if now >= self.0.expires_at {
            return Err(MailboxLimitError::WindowClosed);
        }
        Ok(())
    }

    /// Compute the next server-derived reply depth without overflow or reset.
    /// The caller must bind current_depth to the original immutable root/input.
    pub fn next_reply_depth(&self, current_depth: u32) -> Result<u32, MailboxLimitError> {
        current_depth
            .checked_add(1)
            .filter(|next| *next <= self.0.max_reply_depth)
            .ok_or(MailboxLimitError::DepthExceeded)
    }

    /// Check a slot against a count the caller must obtain under its ledger lock.
    /// A copied/stale count or this pure check does not reserve a concurrent slot.
    pub fn check_slot(&self, active: u32) -> Result<(), MailboxLimitError> {
        if active >= self.0.max_concurrent.get() {
            return Err(MailboxLimitError::NoSlot);
        }
        Ok(())
    }
}

impl<'de> Deserialize<'de> for MailboxLimits {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        MailboxLimitsParts::deserialize(deserializer)?
            .try_into()
            .map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for MailboxLimits {
    fn schema_name() -> Cow<'static, str> {
        "MailboxLimits".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        MailboxLimitsParts::json_schema(generator)
    }
}

/// A finite-limit data/boundary failure, without participant content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailboxLimitError {
    MissingDimension { dimension: &'static str },
    NoCall,
    NoWallTime,
    RootTooSmall,
    InvalidWindow,
    NotYetIssued,
    WindowClosed,
    DepthExceeded,
    NoSlot,
}

impl std::fmt::Display for MailboxLimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::MissingDimension { dimension } => {
                return write!(f, "mailbox ceiling must explicitly meter {dimension}")
            }
            Self::NoCall => "mailbox attempt ceiling must cover at least one call",
            Self::NoWallTime => "mailbox attempt ceiling must cover positive wall time",
            Self::RootTooSmall => "mailbox root ceiling does not cover its attempt ceiling",
            Self::InvalidWindow => "mailbox limits expiry must follow issuance",
            Self::NotYetIssued => "mailbox limits window has not opened",
            Self::WindowClosed => "mailbox limits window has closed",
            Self::DepthExceeded => "mailbox reply depth would exceed its root bound",
            Self::NoSlot => "mailbox concurrent limit has no available slot",
        })
    }
}

impl std::error::Error for MailboxLimitError {}

#[cfg(test)]
mod tests;
