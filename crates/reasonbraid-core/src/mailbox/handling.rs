//! Prepared handling lifecycle and accounting decisions, not ledger mutations.
//!
//! A state value is DATA. The caller must load the original command under its
//! actual ledger lock, verify authority/custody and commit any reply, quota,
//! settlement, input acknowledgement and receipt atomically. This module cannot
//! establish those facts from a parsed state, report or transition.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{BudgetDimensions, TransitionError};

use super::MailboxResources;

/// Ordinary handling state, distinct from a message's delivery/ACK state.
/// Zero-field states use closed struct variants so serde rejects extra fields.
/// Unknown is closed to ordinary execution; separate authorized adjudication
/// must preserve its history rather than restart this physical command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum MailboxHandlingState {
    /// Private original reservation, certified not yet outwardly exposed.
    Reserved {},
    /// Returning the original body/command is conservative exposure, not proof
    /// that the node or provider began execution.
    Offered {},
    /// The node journaled the command; the input is still unacknowledged.
    Received {},
    OutcomeUnknown {},
    /// Only after the guarded reply/accounting/input-ACK/receipt commit.
    Answered {},
    /// A known result settled without an automatic reply or answered ACK.
    ClosedNoReply {
        reason: MailboxNoReplyReason,
    },
    /// Certified private/unexposed cancellation only; never an expiry shortcut.
    ReleasedUnexposed {},
}

impl MailboxHandlingState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Reserved {} => "reserved",
            Self::Offered {} => "offered",
            Self::Received {} => "received",
            Self::OutcomeUnknown {} => "outcome_unknown",
            Self::Answered {} => "answered",
            Self::ClosedNoReply { .. } => "closed_no_reply",
            Self::ReleasedUnexposed {} => "released_unexposed",
        }
    }

    /// Closed to ordinary transitions, including retry. This is not a claim that
    /// an unknown attempt has been measured or its hold settled/released.
    pub fn is_closed_for_ordinary_handling(self) -> bool {
        matches!(
            self,
            Self::OutcomeUnknown {}
                | Self::Answered {}
                | Self::ClosedNoReply { .. }
                | Self::ReleasedUnexposed {}
        )
    }

    /// Apply a pure transition after the caller verifies its actual premises.
    /// Exact replay must return its stored receipt BEFORE applying a transition;
    /// a repeated state or flag alone does not deduplicate a conflicting report.
    pub fn apply(self, event: MailboxHandlingTransition) -> Result<Self, TransitionError> {
        use MailboxHandlingState::*;
        use MailboxHandlingTransition::*;
        match (self, event) {
            (Reserved {}, Expose) => Ok(Offered {}),
            (Reserved {}, ReleaseUnexposed) => Ok(ReleasedUnexposed {}),
            (Offered {}, RecordReceipt) => Ok(Received {}),
            (Offered {} | Received {}, MarkUnknown) => Ok(OutcomeUnknown {}),
            (Offered {} | Received {}, CommitAnswer) => Ok(Answered {}),
            (Offered {} | Received {}, CommitNoReply { reason }) => Ok(ClosedNoReply { reason }),
            _ => Err(TransitionError {
                aggregate: "MailboxHandling",
                from: self.as_str(),
                event: event.as_str(),
            }),
        }
    }

    /// Describe accounting without changing a ledger or authenticating usage.
    /// `held` must come from the stored original reservation, not report fields.
    /// Keep the full original hold for every open or unknown state regardless of
    /// reported counts. Preserve observations separately; they are not a refund.
    pub fn accounting_decision(
        self,
        held: &MailboxResources,
        reported: &BudgetDimensions,
    ) -> MailboxAccountingDecision {
        match self {
            Self::Reserved {} | Self::Offered {} | Self::Received {} | Self::OutcomeUnknown {} => {
                MailboxAccountingDecision::RetainFullHold
            }
            Self::ReleasedUnexposed {} => MailboxAccountingDecision::ReleaseUnexposed,
            Self::Answered {} | Self::ClosedNoReply { .. } => {
                MailboxAccountingDecision::SettleKnown {
                    charged: reported.unknown_charged_at(&held.dimensions()),
                }
            }
        }
    }
}

/// Named known outcomes that close accounting without an automatic reply.
/// Existing manual ACKs remain untouched; missing telemetry still costs the
/// applicable held dimension. A reason is not proof that a guard was checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MailboxNoReplyReason {
    KnownFailure,
    Nonpublishable,
    InputExpired,
    AuthorityRevoked,
    PolicyChanged,
    RoleRetired,
    ReplyRefused,
    InputAcknowledged,
    /// Known answer cannot consume sender quota, including absent configuration.
    ReplyQuotaUnavailable,
}

/// Transient operations, deliberately not a deserializable wire permit.
/// Callers own current guards, original completion proof and atomic effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHandlingTransition {
    Expose,
    RecordReceipt,
    MarkUnknown,
    CommitAnswer,
    CommitNoReply { reason: MailboxNoReplyReason },
    ReleaseUnexposed,
}

impl MailboxHandlingTransition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expose => "expose",
            Self::RecordReceipt => "record_receipt",
            Self::MarkUnknown => "mark_unknown",
            Self::CommitAnswer => "commit_answer",
            Self::CommitNoReply { .. } => "commit_no_reply",
            Self::ReleaseUnexposed => "release_unexposed",
        }
    }
}

/// Transient ledger decision DATA, deliberately not a serialized accounting
/// selector. The guarded ledger owns exactly-once mutation and checked sums.
#[derive(Clone, Debug, PartialEq)]
pub enum MailboxAccountingDecision {
    RetainFullHold,
    ReleaseUnexposed,
    /// Known terminal outcomes conservatively charge missing dimensions at the
    /// held amount. Actual zero and over-hold counts stay as reported.
    SettleKnown {
        charged: BudgetDimensions,
    },
}

#[cfg(test)]
mod tests;
