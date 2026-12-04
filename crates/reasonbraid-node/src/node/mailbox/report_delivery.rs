//! Fixed durable report transport, independent of original execution custody.
use super::Node;
use crate::NodeState;
use crate::{
    MailboxExchangeError, MailboxJournalError, MailboxReportAcceptance,
    MailboxReportAcceptanceState, MailboxReportDeliveryReceipt, MailboxReportDisposition,
    MailboxWireMetadata, MailboxWireMetadataResult, MailboxWireOperation, MailboxWireReportState,
    PreparedMailboxExchange,
};
use chrono::Utc;
use reasonbraid_core::{EventId, MailboxCommandId};

/// Confirmed transport history or a pending fixed report. Neither grants
/// execution, proves completion, settles resources or acknowledges an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailboxReportDeliveryProgress {
    Recorded(MailboxReportDeliveryReceipt),
    Deferred,
}
/// One bounded marker scan and its observed delivery results. The cursor is
/// scan DATA, not a delivery watermark; deferred reports remain pending.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxReportDeliveryPage {
    pub recorded: Vec<MailboxReportDeliveryReceipt>,
    pub deferred: Vec<MailboxCommandId>,
    pub next_after: Option<EventId>,
}
pub enum MailboxReportDeliveryError {
    MissingReport,
    ForeignNode,
    Journal(Box<MailboxJournalError>),
    Channel(MailboxExchangeError),
    Refused(Box<MailboxWireMetadata>),
    Incomplete,
}
impl From<MailboxJournalError> for MailboxReportDeliveryError {
    fn from(error: MailboxJournalError) -> Self {
        Self::Journal(Box::new(error))
    }
}
impl From<MailboxExchangeError> for MailboxReportDeliveryError {
    fn from(error: MailboxExchangeError) -> Self {
        Self::Channel(error)
    }
}
impl std::fmt::Display for MailboxReportDeliveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::MissingReport => "fixed original mailbox report is not recorded",
            Self::ForeignNode => "mailbox report belongs to another original node",
            Self::Journal(_) => "mailbox report delivery journal did not complete",
            Self::Channel(_) => {
                "mailbox report exchange did not complete; reconcile original identifiers"
            }
            Self::Refused(_) => "mailbox report delivery was refused",
            Self::Incomplete => "mailbox report acceptance history is incomplete",
        })
    }
}
impl std::fmt::Debug for MailboxReportDeliveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for MailboxReportDeliveryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Journal(error) => Some(&**error),
            Self::Channel(error) => Some(error),
            _ => None,
        }
    }
}

/// Private lifecycle path, never a caller-supplied permission or transport field.
#[derive(Clone, Copy)]
enum DeliveryPhase {
    Schedulable,
    Reconciling,
}

impl Node {
    /// Scan at most `limit` (1..=16) immutable report markers and deliver their
    /// pending reports through `deliver_mailbox_report`. Acknowledged markers
    /// count toward the limit and are validated before omission. Follow a scan
    /// continuation even when both result vectors are empty.
    ///
    /// Each acceptance is durable before the next exchange. On error or caller
    /// cancellation, retry the same input cursor: earlier acceptances are then
    /// omitted, and remaining fixed intents are reconciled without new execution.
    /// No partial page is returned on error. Start a fresh sweep from `None` on
    /// reconnect to revisit Offline deferrals and newly inserted earlier events.
    /// `next_after: None` means this scan reached its end, not that every report
    /// was delivered. This method starts no background worker or producer.
    pub async fn deliver_pending_mailbox_reports(
        &self,
        after: Option<EventId>,
        limit: u32,
    ) -> Result<MailboxReportDeliveryPage, MailboxReportDeliveryError> {
        self.deliver_mailbox_report_page(after, limit, DeliveryPhase::Schedulable)
            .await
    }

    async fn deliver_mailbox_report_page(
        &self,
        after: Option<EventId>,
        limit: u32,
        phase: DeliveryPhase,
    ) -> Result<MailboxReportDeliveryPage, MailboxReportDeliveryError> {
        let pending = self.journal.pending_mailbox_reports(after, limit).await?;
        let mut page = MailboxReportDeliveryPage {
            recorded: Vec::new(),
            deferred: Vec::new(),
            next_after: pending.next_after,
        };
        for saved in pending.reports {
            let command = saved.report.command_id;
            match self.deliver_mailbox_report_in_phase(command, phase).await? {
                MailboxReportDeliveryProgress::Recorded(receipt) => page.recorded.push(receipt),
                MailboxReportDeliveryProgress::Deferred => page.deferred.push(command),
            }
        }
        Ok(page)
    }

    /// Only the actual reconnect path uses this phase, after its handshake and
    /// ordinary cursor synchronization. Every reconnect begins a fresh sweep.
    pub(in crate::node) async fn reconcile_mailbox_reports(
        &self,
    ) -> Result<(), MailboxReportDeliveryError> {
        let mut after = None;
        loop {
            let page = self
                .deliver_mailbox_report_page(after, 16, DeliveryPhase::Reconciling)
                .await?;
            if !page.deferred.is_empty() {
                return Err(MailboxReportDeliveryError::Incomplete);
            }
            match page.next_after {
                Some(next) => after = Some(next),
                None => return Ok(()),
            }
        }
    }

    /// Deliver only the original immutable journal report, event, version and
    /// disposition. Caller supplies no report/body/count/mode or actor selector.
    /// Scope derives from its checked original command and issuing node.
    ///
    /// Node clones serialize delivery. Offline defers a pending report; an
    /// already recorded acceptance returns historical DATA without transport.
    /// Cancellation/uncertain exchange leaves the same durable intent pending.
    /// A replacement carrier lease cannot replace the first acceptance epoch.
    /// Reopening can replay this fixed outbox data, never restore a producer or
    /// infer known completion from a stored report. Actual host proof belongs
    /// to the original report writer. No local budget is changed and no separate
    /// input-ACK request is issued; the server owns its guarded report effects.
    pub async fn deliver_mailbox_report(
        &self,
        command: MailboxCommandId,
    ) -> Result<MailboxReportDeliveryProgress, MailboxReportDeliveryError> {
        self.deliver_mailbox_report_in_phase(command, DeliveryPhase::Schedulable)
            .await
    }

    async fn deliver_mailbox_report_in_phase(
        &self,
        command: MailboxCommandId,
        phase: DeliveryPhase,
    ) -> Result<MailboxReportDeliveryProgress, MailboxReportDeliveryError> {
        let _delivery = self.mailbox.report_delivery.lock().await;
        let original = self
            .journal
            .mailbox_command(command)
            .await?
            .ok_or(MailboxReportDeliveryError::MissingReport)?;
        if original.claim.context.node_id != self.node_id() {
            return Err(MailboxReportDeliveryError::ForeignNode);
        }
        let saved = self
            .journal
            .mailbox_report(command)
            .await?
            .ok_or(MailboxReportDeliveryError::MissingReport)?;
        if let Some(receipt) = self.journal.mailbox_report_acceptance(command).await? {
            return Ok(MailboxReportDeliveryProgress::Recorded(receipt));
        }
        let allowed = match phase {
            DeliveryPhase::Schedulable => self.is_schedulable().await,
            DeliveryPhase::Reconciling => self.state().await == NodeState::Reconciling,
        };
        if !allowed {
            return Ok(MailboxReportDeliveryProgress::Deferred);
        }
        let input = original.command.as_parts().input.as_parts();
        let operation = match saved.disposition {
            MailboxReportDisposition::Ordinary => MailboxWireOperation::Report {
                event_id: saved.event_id,
                report: saved.report,
            },
            MailboxReportDisposition::CompletionUncertain => {
                MailboxWireOperation::ReportUncertain {
                    event_id: saved.event_id,
                    report: saved.report,
                }
            }
        };
        let captured = self.channel.prepare_mailbox_exchange(
            operation,
            input.tenant_id,
            input.recipient_role,
        )?;
        if captured.context_data().node_id != original.claim.context.node_id {
            return Err(MailboxReportDeliveryError::ForeignNode);
        }
        let reply = self
            .channel
            .send_prepared_mailbox_exchange(captured)
            .await?;
        let PreparedMailboxExchange::Metadata(metadata) = reply else {
            return Err(MailboxReportDeliveryError::Incomplete);
        };
        let MailboxWireMetadataResult::ReportAccepted {
            event_id,
            command_id,
            state,
            accepted_lease_epoch,
            channel_version,
            accepted_at,
            ..
        } = metadata.result()
        else {
            return Err(MailboxReportDeliveryError::Refused(metadata));
        };
        let state = match state {
            MailboxWireReportState::Answered => MailboxReportAcceptanceState::Answered,
            MailboxWireReportState::ClosedNoReply => MailboxReportAcceptanceState::ClosedNoReply,
            MailboxWireReportState::OutcomeUnknown => MailboxReportAcceptanceState::OutcomeUnknown,
        };
        self.journal
            .record_mailbox_report_acceptance(
                &MailboxReportAcceptance {
                    event_id: *event_id,
                    command_id: *command_id,
                    channel_version: *channel_version,
                    accepted_lease_epoch: *accepted_lease_epoch,
                    state,
                    accepted_at: (*accepted_at).into(),
                },
                Utc::now(),
            )
            .await?;
        let receipt = self
            .journal
            .mailbox_report_acceptance(command)
            .await?
            .ok_or(MailboxReportDeliveryError::Incomplete)?;
        Ok(MailboxReportDeliveryProgress::Recorded(receipt))
    }
}

#[cfg(all(test, unix))]
mod tests;
