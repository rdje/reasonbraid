//! Channel9 service adapter; actual caller guards retain all authority predicates.
use crate::{
    mailbox::{
        claim, inspection, receipt,
        settlement::{preproducer, report},
    },
    NodeChannelState,
};

pub(crate) mod codec;
pub(crate) mod http;
pub(crate) mod metadata;
use codec::{Operation, Request};
use metadata::ResultData;

/// Preserve actual domain/guard errors, especially unconfirmed commits. The
/// public diagnostic is fixed; an HTTP caller must not serialize the source.
#[derive(Debug)]
pub(crate) enum Error {
    Claim(claim::Error),
    Report(report::guarded::Error),
    Codec(codec::Error),
    IncompleteMetadata,
}
impl From<claim::Error> for Error {
    fn from(value: claim::Error) -> Self {
        Self::Claim(value)
    }
}
impl From<report::guarded::Error> for Error {
    fn from(value: report::guarded::Error) -> Self {
        Self::Report(value)
    }
}
impl From<codec::Error> for Error {
    fn from(value: codec::Error) -> Self {
        Self::Codec(value)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("prepared mailbox service did not complete")
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Claim(error) => Some(error),
            Self::Report(error) => Some(error),
            Self::Codec(error) => Some(error),
            Self::IncompleteMetadata => None,
        }
    }
}

/// Actual services own routing/credentials, current authority, lock ordering,
/// commit and rollback. This adapter cannot acquire another tenant transaction
/// or manufacture an original callback/host owner from stored metadata.
pub(crate) async fn dispatch(state: &NodeChannelState, request: Request) -> Result<Vec<u8>, Error> {
    let codec::Parts {
        node_id,
        fencing_token,
        lease_epoch,
        operation,
        ..
    } = request.into_parts();
    let result = match operation {
        Operation::Claim { request_id } => {
            match claim::delivery::admit(
                state,
                &node_id,
                &fencing_token,
                lease_epoch,
                claim::Request { request_id },
            )
            .await?
            {
                claim::select::Outcome::Original { receipt, value } => {
                    // Only the actual creating branch can return BODY. Replays,
                    // inspection, errors and unconfirmed commits never reach it.
                    return codec::encode_original(receipt.request_id, value).map_err(Error::from);
                }
                claim::select::Outcome::OfferedReplay(receipt) => metadata::known(receipt),
                claim::select::Outcome::Empty { receipt, replayed } => ResultData::Empty {
                    request_id: receipt.request_id,
                    authorization_id: receipt.authz_ref,
                    decided_at: receipt.decided_at.into(),
                    replayed,
                },
                claim::select::Outcome::NotAdmitted { scanned } => {
                    ResultData::NotAdmitted { scanned }
                }
                claim::select::Outcome::Denied { record_id, .. } => metadata::denied(&record_id)?,
            }
        }
        Operation::Receipt { command_id } => {
            match receipt::guarded::record(state, &node_id, &fencing_token, lease_epoch, command_id)
                .await?
            {
                receipt::Outcome::Recorded(value) => received(value, false)?,
                receipt::Outcome::Existing(value) => received(value, true)?,
                receipt::Outcome::Refused(reason) => ResultData::Refused {
                    reason: reason.into(),
                    authorization_id: None,
                },
            }
        }
        Operation::Report {
            event_id,
            report: value,
        } => {
            match report::guarded::accept(
                state,
                &node_id,
                &fencing_token,
                lease_epoch,
                report::guarded::Request {
                    event: event_id,
                    report: value,
                },
            )
            .await?
            {
                report::Outcome::Recorded(value) => metadata::report(value, false)?,
                report::Outcome::Existing(value) => metadata::report(value, true)?,
                report::Outcome::Refused(reason) => ResultData::Refused {
                    reason: reason.into(),
                    authorization_id: None,
                },
                report::Outcome::Collision => {
                    return Err(Error::Report(report::guarded::Error::RollbackRequired))
                }
            }
        }
        Operation::InspectCommand { command_id } => {
            match inspection::command(state, &node_id, &fencing_token, lease_epoch, command_id)
                .await?
            {
                inspection::Outcome::Found(snapshot) => ResultData::Inspection { snapshot },
                inspection::Outcome::NotFound => ResultData::NotFound,
                inspection::Outcome::Incomplete => ResultData::Incomplete,
                inspection::Outcome::Denied { record_id, .. } => metadata::denied(&record_id)?,
            }
        }
        Operation::ReportUncertain {
            event_id,
            report: value,
        } => {
            match report::guarded::archive_uncertain(
                state,
                &node_id,
                &fencing_token,
                lease_epoch,
                report::guarded::Request {
                    event: event_id,
                    report: value,
                },
            )
            .await?
            {
                report::Outcome::Recorded(value) => metadata::report(value, false)?,
                report::Outcome::Existing(value) => metadata::report(value, true)?,
                report::Outcome::Refused(reason) => ResultData::Refused {
                    reason: reason.into(),
                    authorization_id: None,
                },
                report::Outcome::Collision => {
                    return Err(Error::Report(report::guarded::Error::RollbackRequired))
                }
            }
        }
        Operation::CheckStart { command_id } => {
            match preproducer::check(state, &node_id, &fencing_token, lease_epoch, command_id)
                .await?
            {
                preproducer::Outcome::Checked(value) => metadata::start(value)?,
                preproducer::Outcome::Denied { record_id, .. } => metadata::denied(&record_id)?,
                preproducer::Outcome::NotFound => ResultData::NotFound,
                preproducer::Outcome::Closed => ResultData::Refused {
                    reason: metadata::Refusal::Closed,
                    authorization_id: None,
                },
                preproducer::Outcome::WindowClosed => ResultData::Refused {
                    reason: metadata::Refusal::WindowClosed,
                    authorization_id: None,
                },
                preproducer::Outcome::Ineligible(reason) => ResultData::Refused {
                    reason: metadata::Refusal::Ineligible { reason },
                    authorization_id: None,
                },
            }
        }
        Operation::InspectClaim { request_id } => {
            match inspection::request::inspect(
                state,
                &node_id,
                &fencing_token,
                lease_epoch,
                claim::Request { request_id },
            )
            .await?
            {
                inspection::request::Outcome::Command(snapshot) => {
                    ResultData::Inspection { snapshot }
                }
                inspection::request::Outcome::Empty(receipt) => {
                    ResultData::HistoricalEmpty { receipt }
                }
                inspection::request::Outcome::NotFound => ResultData::NotFound,
                inspection::request::Outcome::Incomplete => ResultData::Incomplete,
                inspection::request::Outcome::Denied { record_id, .. } => {
                    metadata::denied(&record_id)?
                }
            }
        }
        Operation::PublishSaved {
            report_event_id,
            correction_id,
            reason,
        } => {
            match report::correction::guarded::publish(
                state,
                &node_id,
                &fencing_token,
                lease_epoch,
                report::correction::guarded::Intent {
                    report_event: report_event_id,
                    correction: correction_id,
                    reason,
                },
            )
            .await?
            {
                report::correction::Outcome::Published(value) => {
                    metadata::correction(value, false)?
                }
                report::correction::Outcome::Existing(value) => metadata::correction(value, true)?,
                report::correction::Outcome::Denied { record_id, .. } => {
                    metadata::denied(&record_id)?
                }
                report::correction::Outcome::Refused { record_id, reason } => ResultData::Refused {
                    reason: reason.into(),
                    authorization_id: Some(metadata::parsed(&record_id)?),
                },
            }
        }
    };
    metadata::encode(result)
}
fn received(value: receipt::Receipt, replayed: bool) -> Result<ResultData, Error> {
    Ok(ResultData::Received {
        command_id: metadata::parsed(&value.command_id)?,
        exposed_at: value.exposed_at.into(),
        received_at: value.received_at.into(),
        replayed,
    })
}

/// The complete current mailbox publication comes from these actual DTOs.
/// Kept test-only so production does not acquire a schema generator dependency.
#[cfg(test)]
pub(crate) fn schemas() -> Vec<(&'static str, schemars::Schema)> {
    vec![
        ("mailbox-request", codec::request_schema::schema()),
        (
            "mailbox-original-response",
            metadata::response_schema::original_schema(),
        ),
        (
            "mailbox-metadata-response",
            metadata::response_schema::metadata_schema(),
        ),
    ]
}
