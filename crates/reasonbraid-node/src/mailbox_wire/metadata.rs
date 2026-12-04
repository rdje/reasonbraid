//! Closed metadata DATA and represented structure, never actual history proof.
use super::{invalid_json, MailboxWireError, PREPARED_MAILBOX_WIRE_VERSION};
use chrono::{DateTime, Utc};
use reasonbraid_core::{
    AgentRoleId, AuthorizationRecordId, EventId, MailboxCommandId, MailboxHandlingState,
    MailboxMessageRef, MailboxNoReplyReason, MailboxReservationId, MailboxResources, MailboxUsage,
    NodeId, ProviderAttemptId, RequestId, TenantId, UtcTimestamp, MAX_MAILBOX_REFERENCE_BYTES,
};
use serde::{Deserialize, Deserializer, Serialize};

/// Three maximum escaped references plus the published fixed metadata allowance.
pub const MAX_MAILBOX_WIRE_METADATA_JSON_BYTES: usize = 6 * 3 * MAX_MAILBOX_REFERENCE_BYTES + 4096;

// Canonical metadata includes nullable slots; missing is not explicit null.
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

/// First report bookkeeping, not original execution or permission proof.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailboxWireReportReceiptData {
    pub event_id: EventId,
    pub accepted_lease_epoch: i64,
    pub channel_version: i64,
    pub accepted_at: UtcTimestamp,
    #[serde(deserialize_with = "nullable")]
    pub reply_message_id: Option<MailboxMessageRef>,
}
/// Explicit correction DATA; original unknown accounting remains independent.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailboxWireCorrectionReceiptData {
    pub correction_id: EventId,
    pub reply_message_id: MailboxMessageRef,
    pub recorded_at: UtcTimestamp,
}
/// Body-free historical command projection. This proves no stored history.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailboxWireInspectionData {
    pub command_id: MailboxCommandId,
    pub request_id: RequestId,
    pub input_message_id: MailboxMessageRef,
    pub reservation_id: MailboxReservationId,
    pub issuing_lease_epoch: i64,
    pub issued_at: UtcTimestamp,
    pub expires_at: UtcTimestamp,
    pub held: MailboxResources,
    pub state: MailboxHandlingState,
    pub exposed_at: UtcTimestamp,
    #[serde(deserialize_with = "nullable")]
    pub received_at: Option<UtcTimestamp>,
    #[serde(deserialize_with = "nullable")]
    pub closed_at: Option<UtcTimestamp>,
    #[serde(deserialize_with = "nullable")]
    pub attempt_id: Option<ProviderAttemptId>,
    #[serde(deserialize_with = "nullable")]
    pub reported_usage: Option<MailboxUsage>,
    #[serde(deserialize_with = "nullable")]
    pub charged_dimensions: Option<MailboxResources>,
    #[serde(deserialize_with = "nullable")]
    pub input_acknowledged_at: Option<UtcTimestamp>,
    #[serde(deserialize_with = "nullable")]
    pub report_receipt: Option<MailboxWireReportReceiptData>,
    #[serde(deserialize_with = "nullable")]
    pub correction_receipt: Option<MailboxWireCorrectionReceiptData>,
}
impl MailboxWireInspectionData {
    fn valid(&self) -> bool {
        if self.issuing_lease_epoch <= 0
            || self.issued_at >= self.expires_at
            || self.exposed_at < self.issued_at
            || self.exposed_at >= self.expires_at
            || self.received_at.is_some_and(|at| at < self.exposed_at)
            || self.closed_at.is_some_and(|at| {
                at < self.exposed_at || self.received_at.is_some_and(|received| at < received)
            })
        {
            return false;
        }
        use MailboxHandlingState::*;
        if matches!(self.state, Offered {} | Received {}) {
            return self.received_at.is_some() == matches!(self.state, Received {})
                && self.closed_at.is_none()
                && self.attempt_id.is_none()
                && self.reported_usage.is_none()
                && self.charged_dimensions.is_none()
                && self.report_receipt.is_none()
                && self.correction_receipt.is_none();
        }
        if !matches!(
            self.state,
            OutcomeUnknown {} | Answered {} | ClosedNoReply { .. }
        ) {
            return false;
        }
        let (Some(closed), Some(_), Some(report)) = (
            self.closed_at,
            self.attempt_id,
            self.report_receipt.as_ref(),
        ) else {
            return false;
        };
        if report.accepted_lease_epoch <= 0
            || report.channel_version != i64::from(PREPARED_MAILBOX_WIRE_VERSION)
            || report.accepted_at < closed
        {
            return false;
        }
        if matches!(self.state, OutcomeUnknown {}) {
            return self.charged_dimensions.is_none()
                && report.reply_message_id.is_none()
                && self.correction_receipt.as_ref().is_none_or(|correction| {
                    correction.recorded_at >= report.accepted_at
                        && self.input_acknowledged_at.is_some()
                });
        }
        let usage = self.reported_usage.as_ref();
        // Known zero/over-hold observations survive; absent dimensions stay held.
        let expected = MailboxResources {
            calls: usage.and_then(|u| u.calls).unwrap_or(self.held.calls),
            input_tokens: usage
                .and_then(|u| u.input_tokens)
                .unwrap_or(self.held.input_tokens),
            output_tokens: usage
                .and_then(|u| u.output_tokens)
                .unwrap_or(self.held.output_tokens),
            wall_clock_seconds: usage
                .and_then(|u| u.wall_clock_seconds)
                .unwrap_or(self.held.wall_clock_seconds),
        };
        self.charged_dimensions.as_ref() == Some(&expected)
            && self.correction_receipt.is_none()
            && report.reply_message_id.is_some() == matches!(self.state, Answered {})
            && (!matches!(self.state, Answered {}) || self.input_acknowledged_at.is_some())
    }
}
/// Stored Empty decision, not a current empty-mailbox or issuing-epoch assertion.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailboxWireHistoricalEmptyData {
    pub request_id: RequestId,
    pub issuing_lease_epoch: i64,
    pub channel_version: i64,
    pub authz_ref: AuthorizationRecordId,
    pub decided_at: UtcTimestamp,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailboxWireReportState {
    Answered,
    ClosedNoReply,
    OutcomeUnknown,
}
/// Closed refusals have no arbitrary driver or participant reason text.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case", deny_unknown_fields)]
pub enum MailboxWireRefusal {
    NotFound {},
    Incomplete {},
    NotExposed {},
    Closed {},
    ClockBeforeHistory {},
    PublicationRequired {},
    InvalidDisposition {},
    InvalidContext {},
    InvalidPublication {},
    Conflict {},
    NotUnknownAnswer {},
    SendPermission {},
    WindowClosed {},
    Ineligible { reason: MailboxNoReplyReason },
    Publication { reason: MailboxNoReplyReason },
}
/// Body-free result DATA, never current permission or original custody.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MailboxWireMetadataResult {
    ClaimKnown {
        request_id: RequestId,
        command_id: MailboxCommandId,
        authorization_id: AuthorizationRecordId,
        decided_at: DateTime<Utc>,
    },
    Empty {
        request_id: RequestId,
        authorization_id: AuthorizationRecordId,
        decided_at: DateTime<Utc>,
        replayed: bool,
    },
    NotAdmitted {
        scanned: u64,
    },
    Received {
        command_id: MailboxCommandId,
        exposed_at: DateTime<Utc>,
        received_at: DateTime<Utc>,
        replayed: bool,
    },
    ReportAccepted {
        event_id: EventId,
        command_id: MailboxCommandId,
        state: MailboxWireReportState,
        accepted_lease_epoch: i64,
        channel_version: i64,
        accepted_at: DateTime<Utc>,
        replayed: bool,
    },
    Inspection {
        snapshot: Box<MailboxWireInspectionData>,
    },
    HistoricalEmpty {
        receipt: MailboxWireHistoricalEmptyData,
    },
    StartChecked {
        command_id: MailboxCommandId,
        tenant_id: TenantId,
        recipient_role: AgentRoleId,
        node_id: String,
        lease_epoch: i64,
        checked_at: DateTime<Utc>,
        handle_authorization_id: AuthorizationRecordId,
        send_authorization_id: AuthorizationRecordId,
    },
    CorrectionPublished {
        correction_id: EventId,
        report_event_id: EventId,
        reply_message_id: MailboxMessageRef,
        recorded_at: DateTime<Utc>,
        replayed: bool,
    },
    NotFound {},
    Incomplete {},
    Denied {
        authorization_id: AuthorizationRecordId,
    },
    Refused {
        reason: MailboxWireRefusal,
        #[serde(deserialize_with = "nullable")]
        authorization_id: Option<AuthorizationRecordId>,
    },
}
impl MailboxWireMetadataResult {
    fn valid(&self) -> bool {
        match self {
            Self::NotAdmitted { scanned } => *scanned <= 64,
            Self::Received {
                exposed_at,
                received_at,
                ..
            } => received_at >= exposed_at,
            Self::ReportAccepted {
                accepted_lease_epoch,
                channel_version,
                ..
            } => {
                *accepted_lease_epoch > 0
                    && *channel_version == i64::from(PREPARED_MAILBOX_WIRE_VERSION)
            }
            Self::Inspection { snapshot } => snapshot.valid(),
            Self::HistoricalEmpty { receipt } => {
                receipt.issuing_lease_epoch > 0
                    && receipt.channel_version == i64::from(PREPARED_MAILBOX_WIRE_VERSION)
            }
            Self::StartChecked {
                node_id,
                lease_epoch,
                handle_authorization_id,
                send_authorization_id,
                ..
            } => {
                *lease_epoch > 0
                    && node_id.len() <= 128
                    && (node_id.parse::<NodeId>().is_ok() || node_id.parse::<AgentRoleId>().is_ok())
                    && handle_authorization_id != send_authorization_id
            }
            _ => true,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    channel_version: u32,
    result: MailboxWireMetadataResult,
}
/// Bounded structure only. Remote origin, current context and complete actual
/// stored history remain independent premises for later integration.
#[derive(Clone, Serialize)]
#[serde(transparent)]
pub struct MailboxWireMetadata(Frame);
impl MailboxWireMetadata {
    pub fn from_json_slice(bytes: &[u8]) -> Result<Self, MailboxWireError> {
        if bytes.len() > MAX_MAILBOX_WIRE_METADATA_JSON_BYTES {
            return Err(MailboxWireError::TooLarge {
                bytes: bytes.len(),
                maximum: MAX_MAILBOX_WIRE_METADATA_JSON_BYTES,
            });
        }
        let frame: Frame = serde_json::from_slice(bytes).map_err(invalid_json)?;
        if frame.channel_version != PREPARED_MAILBOX_WIRE_VERSION {
            return Err(MailboxWireError::UnsupportedVersion);
        }
        if !frame.result.valid() {
            return Err(MailboxWireError::InvalidMetadata);
        }
        Ok(Self(frame))
    }
    pub fn result(&self) -> &MailboxWireMetadataResult {
        &self.0.result
    }
    pub fn into_result(self) -> MailboxWireMetadataResult {
        self.0.result
    }
}
impl std::fmt::Debug for MailboxWireMetadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxWireMetadata { structural DATA; fields omitted }")
    }
}
#[cfg(test)]
mod tests;
