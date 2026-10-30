//! Prepared original-attempt report DATA, separate from any active channel.
//!
//! Identity, outcome and counts are assertions to authenticate and bind against
//! the stored original command. They are not dispatch, completion, measurement
//! or settlement proof. No conversion to a thread report discards that boundary.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{BudgetDimensions, MailboxCommandId, ProviderAttemptId};

use super::MailboxBody;

/// A report about the original supervised attempt of one physical command.
///
/// The command resolves the server-owned input, tenant, root and reservation;
/// the report cannot select those accounting bindings. The attempt identifier
/// correlates the original local attempt and does not prove dispatch occurred.
/// Replay identity belongs to the surrounding durable event/receipt protocol.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MailboxReport {
    pub command_id: MailboxCommandId,
    pub attempt_id: ProviderAttemptId,
    pub outcome: MailboxOutcome,
    /// Missing dimensions remain unknown. Presence is not authenticated usage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<MailboxUsage>,
}

impl MailboxReport {
    /// Preserve independent reported counts without defaults or clamping.
    ///
    /// This does not compute a charge. In particular, an unknown outcome retains
    /// its applicable hold even if some or all reported counts are zero. Known
    /// outcomes still require original custody and conservative unknown-count
    /// settlement against the stored reservation, enforced by the later ledger.
    pub fn reported_usage(&self) -> BudgetDimensions {
        self.usage
            .as_ref()
            .map(MailboxUsage::dimensions)
            .unwrap_or_default()
    }
}

/// Closed outcome DATA, not an input acknowledgement or execution permit.
/// Only an answer carries bounded, exact, storage-compatible participant text.
/// Publishing it still requires authenticated original completion and all current
/// guarded reply checks; a parsed answer does not mean a reply was committed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum MailboxOutcome {
    Answer { body: MailboxBody },
    KnownFailure { reason: MailboxFailureReason },
    Nonpublishable { reason: MailboxNonpublishableReason },
    OutcomeUnknown { reason: MailboxUnknownReason },
}

/// A named known failure, with no arbitrary diagnostic or participant text.
/// A transport/driver error without original completion is unknown instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MailboxFailureReason {
    LocalAdmissionRefused,
    InputUnsupported,
    RuntimeUnavailable,
    ExecutionFailed,
}

/// A known completed output that cannot be an ordinary mailbox body. Preserve
/// original usage but never trim, replace or include invalid output in a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MailboxNonpublishableReason {
    Empty,
    TooLarge,
    ContainsNul,
    InvalidUtf8,
}

/// Why original completion/dispatch cannot be established. None releases a hold,
/// acknowledges the input or authorizes an ordinary second paid attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MailboxUnknownReason {
    DispatchUncertain,
    ProducerUnjoined,
    CompletionUnavailable,
    RecoveryAmbiguous,
}

/// Independent whole nonnegative reported counts. Absent/null is unknown, never
/// zero or a default one-call estimate. Counts above the hold remain observable.
/// Invalid scalars refuse the new shape rather than becoming trusted telemetry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MailboxUsage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_clock_seconds: Option<u64>,
}

impl MailboxUsage {
    /// Project data without authenticating measurement or deciding settlement.
    pub fn dimensions(&self) -> BudgetDimensions {
        BudgetDimensions {
            calls: self.calls,
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            wall_clock_seconds: self.wall_clock_seconds,
        }
    }
}

#[cfg(test)]
mod tests;
