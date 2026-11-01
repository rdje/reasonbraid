//! Request/reply DATA comparisons. Success is no remote-origin or owner proof.
use super::{
    MailboxWireError, MailboxWireInspectionData, MailboxWireMetadata, MailboxWireMetadataResult,
    MailboxWireOperation, MailboxWireOriginalData, MailboxWireRefusal, MailboxWireReportState,
    MailboxWireRequest,
};
use reasonbraid_core::{AgentRoleId, MailboxOutcome, TenantId};

fn checked(matches: bool) -> Result<(), MailboxWireError> {
    if matches {
        Ok(())
    } else {
        Err(MailboxWireError::MismatchedResponse)
    }
}

impl MailboxWireRequest {
    /// Compare a structurally decoded original with this Claim and expected
    /// input scope DATA. No caller-supplied values authenticate a route, current
    /// permission, actual creating receive or retained original producer.
    pub fn check_original_data(
        &self,
        original: &MailboxWireOriginalData,
        tenant_id: TenantId,
        recipient_role: AgentRoleId,
    ) -> Result<(), MailboxWireError> {
        let MailboxWireOperation::Claim { request_id } = &self.0.operation else {
            return Err(MailboxWireError::MismatchedResponse);
        };
        let command = original.command().as_parts();
        let input = command.input.as_parts();
        checked(
            *request_id == original.request_id()
                && command.lease_epoch == self.0.lease_epoch
                && input.tenant_id == tenant_id
                && input.recipient_role == recipient_role,
        )
    }

    /// Restrict metadata to this operation and compare only fields the response
    /// actually echoes. Expected tenant/Role apply to StartChecked; inspection
    /// has no scope echo. Historical epochs need not equal the carrier epoch.
    /// Returning unit creates no permission, receive token or execution owner.
    pub fn check_metadata_data(
        &self,
        metadata: &MailboxWireMetadata,
        tenant_id: TenantId,
        recipient_role: AgentRoleId,
    ) -> Result<(), MailboxWireError> {
        use MailboxWireMetadataResult as R;
        use MailboxWireOperation as O;
        let matches = match (&self.0.operation, metadata.result()) {
            (
                O::Claim {
                    request_id: expected,
                },
                R::ClaimKnown { request_id, .. } | R::Empty { request_id, .. },
            ) => expected == request_id,
            (O::Claim { .. }, R::NotAdmitted { .. } | R::Denied { .. }) => true,
            (
                O::Receipt {
                    command_id: expected,
                },
                R::Received { command_id, .. },
            ) => expected == command_id,
            (
                O::Report {
                    event_id: expected_event,
                    report,
                }
                | O::ReportUncertain {
                    event_id: expected_event,
                    report,
                },
                R::ReportAccepted {
                    event_id,
                    command_id,
                    state,
                    accepted_lease_epoch,
                    replayed,
                    ..
                },
            ) => {
                expected_event == event_id
                    && report.command_id == *command_id
                    && accepted_epoch_matches(*accepted_lease_epoch, self.0.lease_epoch, *replayed)
                    && report_state_matches(&self.0.operation, &report.outcome, *state, *replayed)
            }
            (O::InspectClaim { request_id }, R::Inspection { snapshot }) => {
                request_id == &snapshot.request_id
                    && inspection_epoch_matches(snapshot, self.0.lease_epoch)
            }
            (O::InspectCommand { command_id }, R::Inspection { snapshot }) => {
                command_id == &snapshot.command_id
                    && inspection_epoch_matches(snapshot, self.0.lease_epoch)
            }
            (O::InspectClaim { request_id }, R::HistoricalEmpty { receipt }) => {
                request_id == &receipt.request_id
                    && receipt.issuing_lease_epoch <= self.0.lease_epoch
            }
            (
                O::InspectClaim { .. } | O::InspectCommand { .. },
                R::NotFound {} | R::Incomplete {} | R::Denied { .. },
            ) => true,
            (
                O::CheckStart {
                    command_id: expected,
                },
                R::StartChecked {
                    command_id,
                    tenant_id: tenant,
                    recipient_role: recipient,
                    node_id,
                    lease_epoch,
                    ..
                },
            ) => {
                expected == command_id
                    && *tenant == tenant_id
                    && *recipient == recipient_role
                    && node_id == &self.0.node_id
                    && *lease_epoch == self.0.lease_epoch
            }
            (O::CheckStart { .. }, R::NotFound {} | R::Denied { .. }) => true,
            (
                O::PublishSaved {
                    report_event_id: expected_report,
                    correction_id: expected_correction,
                    ..
                },
                R::CorrectionPublished {
                    report_event_id,
                    correction_id,
                    ..
                },
            ) => expected_report == report_event_id && expected_correction == correction_id,
            (O::PublishSaved { .. }, R::Denied { .. }) => true,
            (
                operation,
                R::Refused {
                    reason,
                    authorization_id,
                },
            ) => refusal_matches(operation, reason, authorization_id.is_some()),
            _ => false,
        };
        checked(matches)
    }
}

fn accepted_epoch_matches(accepted: i64, carrier: i64, replayed: bool) -> bool {
    // Positive epochs/version9 were checked by the independent DATA reader.
    if replayed {
        accepted <= carrier
    } else {
        accepted == carrier
    }
}
fn inspection_epoch_matches(snapshot: &MailboxWireInspectionData, carrier: i64) -> bool {
    snapshot.issuing_lease_epoch <= carrier
        && snapshot
            .report_receipt
            .as_ref()
            .is_none_or(|receipt| receipt.accepted_lease_epoch <= carrier)
}
fn report_state_matches(
    operation: &MailboxWireOperation,
    outcome: &MailboxOutcome,
    state: MailboxWireReportState,
    replayed: bool,
) -> bool {
    use MailboxWireReportState::*;
    if matches!(operation, MailboxWireOperation::ReportUncertain { .. }) {
        return state == OutcomeUnknown;
    }
    match outcome {
        MailboxOutcome::OutcomeUnknown { .. } => state == OutcomeUnknown,
        // Ordinary replay preserves an earlier conservative archive. It cannot
        // promote that archive to known accounting or publish the saved answer.
        _ if state == OutcomeUnknown => replayed,
        MailboxOutcome::Answer { .. } => matches!(state, Answered | ClosedNoReply),
        MailboxOutcome::KnownFailure { .. } | MailboxOutcome::Nonpublishable { .. } => {
            state == ClosedNoReply
        }
    }
}
fn refusal_matches(
    operation: &MailboxWireOperation,
    reason: &MailboxWireRefusal,
    audit: bool,
) -> bool {
    use MailboxWireOperation as O;
    use MailboxWireRefusal::*;
    match operation {
        O::Receipt { .. } => {
            !audit
                && matches!(
                    reason,
                    NotFound {} | Incomplete {} | NotExposed {} | Closed {} | ClockBeforeHistory {}
                )
        }
        O::Report { .. } | O::ReportUncertain { .. } => {
            !audit
                && matches!(
                    reason,
                    NotFound {}
                        | Incomplete {}
                        | NotExposed {}
                        | Closed {}
                        | ClockBeforeHistory {}
                        | PublicationRequired {}
                        | InvalidDisposition {}
                        | InvalidContext {}
                        | InvalidPublication {}
                        | Conflict {}
                )
        }
        O::CheckStart { .. } => {
            !audit && matches!(reason, Closed {} | WindowClosed {} | Ineligible { .. })
        }
        O::PublishSaved { .. } => {
            audit
                && matches!(
                    reason,
                    NotFound {}
                        | Incomplete {}
                        | NotUnknownAnswer {}
                        | Conflict {}
                        | SendPermission {}
                        | Publication { .. }
                )
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
