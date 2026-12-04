//! Closed metadata only. Bodies and credentials have no field in this frame.
use super::codec::{MAX_NODE_BYTES, VERSION};
use crate::mailbox::{claim, inspection, receipt, settlement};
use chrono::{DateTime, Utc};
#[cfg(test)]
use reasonbraid_core::UtcTimestamp;
use reasonbraid_core::{
    AgentRoleId, AuthorizationRecordId, EventId, MailboxCommandId, MailboxMessageRef,
    MailboxNoReplyReason, RequestId, TenantId, MAX_MAILBOX_REFERENCE_BYTES,
};
use serde::Serialize;

// At most three bounded references. The fixed ceiling covers64 keys of32 bytes,
// six JSON syntax bytes per field,16 object pairs,12 u64 resource counts, eight
// other integers, eight48-byte IDs, eight33-byte UTC instants and256 fixed status
// bytes:3768 <=4096. A maximum structural witness checks those shape premises.
// StartChecked has no references: bounded node escaping plus its fixed fields
// also fit4096, independently witnessed below the same complete response cap.
pub(crate) const MAX_JSON_BYTES: usize = 6 * 3 * MAX_MAILBOX_REFERENCE_BYTES + 4096;

#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(
    test,
    schemars(rename = "MailboxMetadataResponse", deny_unknown_fields)
)]
struct Frame {
    channel_version: u32,
    result: ResultData,
}
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(rename = "MailboxMetadataResult", deny_unknown_fields))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ResultData {
    ClaimKnown {
        request_id: RequestId,
        command_id: MailboxCommandId,
        authorization_id: AuthorizationRecordId,
        #[cfg_attr(test, schemars(with = "UtcTimestamp"))]
        decided_at: DateTime<Utc>,
    },
    Empty {
        request_id: RequestId,
        authorization_id: AuthorizationRecordId,
        #[cfg_attr(test, schemars(with = "UtcTimestamp"))]
        decided_at: DateTime<Utc>,
        replayed: bool,
    },
    NotAdmitted {
        scanned: usize,
    },
    Received {
        command_id: MailboxCommandId,
        #[cfg_attr(test, schemars(with = "UtcTimestamp"))]
        exposed_at: DateTime<Utc>,
        #[cfg_attr(test, schemars(with = "UtcTimestamp"))]
        received_at: DateTime<Utc>,
        replayed: bool,
    },
    ReportAccepted {
        event_id: EventId,
        command_id: MailboxCommandId,
        state: ReportState,
        accepted_lease_epoch: i64,
        channel_version: i64,
        #[cfg_attr(test, schemars(with = "UtcTimestamp"))]
        accepted_at: DateTime<Utc>,
        replayed: bool,
    },
    Inspection {
        snapshot: Box<inspection::Snapshot>,
    },
    HistoricalEmpty {
        receipt: inspection::request::HistoricalEmpty,
    },
    StartChecked {
        command_id: MailboxCommandId,
        tenant_id: TenantId,
        recipient_role: AgentRoleId,
        node_id: String,
        lease_epoch: i64,
        #[cfg_attr(test, schemars(with = "UtcTimestamp"))]
        checked_at: DateTime<Utc>,
        handle_authorization_id: AuthorizationRecordId,
        send_authorization_id: AuthorizationRecordId,
    },
    CorrectionPublished {
        correction_id: EventId,
        report_event_id: EventId,
        reply_message_id: MailboxMessageRef,
        #[cfg_attr(test, schemars(with = "UtcTimestamp"))]
        recorded_at: DateTime<Utc>,
        replayed: bool,
    },
    NotFound,
    Incomplete,
    Denied {
        authorization_id: AuthorizationRecordId,
    },
    Refused {
        reason: Refusal,
        authorization_id: Option<AuthorizationRecordId>,
    },
}
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(rename = "MailboxReportState"))]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReportState {
    Answered,
    ClosedNoReply,
    OutcomeUnknown,
}
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(rename = "MailboxRefusal", deny_unknown_fields))]
#[serde(tag = "code", rename_all = "snake_case")]
pub(crate) enum Refusal {
    NotFound,
    Incomplete,
    NotExposed,
    Closed,
    ClockBeforeHistory,
    PublicationRequired,
    InvalidDisposition,
    InvalidContext,
    InvalidPublication,
    Conflict,
    NotUnknownAnswer,
    SendPermission,
    WindowClosed,
    Ineligible { reason: MailboxNoReplyReason },
    Publication { reason: MailboxNoReplyReason },
}
impl From<receipt::Refusal> for Refusal {
    fn from(value: receipt::Refusal) -> Self {
        match value {
            receipt::Refusal::NotFound => Self::NotFound,
            receipt::Refusal::Incomplete => Self::Incomplete,
            receipt::Refusal::NotExposed => Self::NotExposed,
            receipt::Refusal::Closed => Self::Closed,
            receipt::Refusal::ClockBeforeExposure => Self::ClockBeforeHistory,
        }
    }
}
impl From<settlement::Refusal> for Refusal {
    fn from(value: settlement::Refusal) -> Self {
        match value {
            settlement::Refusal::NotFound => Self::NotFound,
            settlement::Refusal::Incomplete => Self::Incomplete,
            settlement::Refusal::NotExposed => Self::NotExposed,
            settlement::Refusal::Closed => Self::Closed,
            settlement::Refusal::PublicationRequired => Self::PublicationRequired,
            settlement::Refusal::InvalidDisposition => Self::InvalidDisposition,
            settlement::Refusal::ClockBeforeHistory => Self::ClockBeforeHistory,
        }
    }
}
impl From<settlement::report::Refusal> for Refusal {
    fn from(value: settlement::report::Refusal) -> Self {
        use settlement::report::Refusal as R;
        match value {
            R::InvalidContext => Self::InvalidContext,
            R::InvalidPublication => Self::InvalidPublication,
            R::Conflict => Self::Conflict,
            R::Incomplete => Self::Incomplete,
            R::Accounting(reason) => reason.into(),
        }
    }
}
impl From<settlement::report::correction::Refusal> for Refusal {
    fn from(value: settlement::report::correction::Refusal) -> Self {
        use settlement::report::correction::Refusal as R;
        match value {
            R::NotFound => Self::NotFound,
            R::Incomplete => Self::Incomplete,
            R::NotUnknownAnswer => Self::NotUnknownAnswer,
            R::Conflict => Self::Conflict,
            R::SendPermission => Self::SendPermission,
            R::Publication(reason) => Self::Publication { reason },
        }
    }
}
pub(super) fn parsed<T: std::str::FromStr>(value: &str) -> Result<T, super::Error> {
    value.parse().map_err(|_| super::Error::IncompleteMetadata)
}
pub(super) fn denied(record_id: &str) -> Result<ResultData, super::Error> {
    Ok(ResultData::Denied {
        authorization_id: parsed(record_id)?,
    })
}
pub(super) fn known(receipt: claim::first::Offer) -> ResultData {
    ResultData::ClaimKnown {
        request_id: receipt.request_id,
        command_id: receipt.command_id,
        authorization_id: receipt.authz_ref,
        decided_at: receipt.decided_at,
    }
}
pub(super) fn start(value: settlement::preproducer::Checked) -> Result<ResultData, super::Error> {
    if value.lease_epoch <= 0
        || value.node_id.len() > MAX_NODE_BYTES
        || !crate::node_channel::is_valid_node_identity(&value.node_id)
    {
        return Err(super::Error::IncompleteMetadata);
    }
    Ok(ResultData::StartChecked {
        command_id: value.command_id,
        tenant_id: value.tenant_id,
        recipient_role: value.recipient_role,
        node_id: value.node_id,
        lease_epoch: value.lease_epoch,
        checked_at: value.checked_at,
        handle_authorization_id: value.handle_authz_ref,
        send_authorization_id: value.send_authz_ref,
    })
}
pub(super) fn report(
    receipt: settlement::report::Receipt,
    replayed: bool,
) -> Result<ResultData, super::Error> {
    let state = match receipt.completion_status.as_str() {
        "answered" => ReportState::Answered,
        "closed_no_reply" => ReportState::ClosedNoReply,
        "outcome_unknown" => ReportState::OutcomeUnknown,
        _ => return Err(super::Error::IncompleteMetadata),
    };
    Ok(ResultData::ReportAccepted {
        event_id: parsed(&receipt.event_id)?,
        command_id: parsed(&receipt.command_id)?,
        state,
        accepted_lease_epoch: receipt.accepted_lease_epoch,
        channel_version: receipt.channel_version,
        accepted_at: receipt.accepted_at,
        replayed,
    })
}
pub(super) fn correction(
    receipt: settlement::report::correction::Receipt,
    replayed: bool,
) -> Result<ResultData, super::Error> {
    Ok(ResultData::CorrectionPublished {
        correction_id: parsed(&receipt.correction_id)?,
        report_event_id: parsed(&receipt.report_event_id)?,
        reply_message_id: MailboxMessageRef::new(receipt.reply_message_id)
            .map_err(|_| super::Error::IncompleteMetadata)?,
        recorded_at: receipt.recorded_at,
        replayed,
    })
}
pub(super) fn encode(result: ResultData) -> Result<Vec<u8>, super::Error> {
    let bytes = serde_json::to_vec(&Frame {
        channel_version: VERSION,
        result,
    })
    .map_err(|_| super::Error::IncompleteMetadata)?;
    if bytes.len() > MAX_JSON_BYTES {
        return Err(super::Error::IncompleteMetadata);
    }
    Ok(bytes)
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
pub(super) mod response_schema;
