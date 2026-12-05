//! Historical own-command DATA. No BODY, permission, custody reconstruction,
//! ACK, ledger repair or execution owner can be produced by this projection.
use super::claim::{self, Error};
use crate::{authority::AuthorizationOutcome, node_channel::MailboxCaller, NodeChannelState};
use reasonbraid_core::{
    EventId, MailboxCommandId, MailboxHandlingState, MailboxMessageRef, MailboxReservationId,
    MailboxResources, MailboxUsage, ProviderAttemptId, RequestId, UtcTimestamp,
};
use serde::Serialize;
use sqlx::{postgres::PgRow, types::Json, Row};
use time::OffsetDateTime;

pub(crate) mod request;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(rename = "MailboxReportReceipt", deny_unknown_fields))]
pub(crate) struct ReportReceipt {
    pub event_id: EventId,
    pub accepted_lease_epoch: i64,
    pub channel_version: i64,
    pub accepted_at: UtcTimestamp,
    pub reply_message_id: Option<MailboxMessageRef>,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(
    test,
    schemars(rename = "MailboxCorrectionReceipt", deny_unknown_fields)
)]
pub(crate) struct CorrectionReceipt {
    pub correction_id: EventId,
    pub reply_message_id: MailboxMessageRef,
    pub recorded_at: UtcTimestamp,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(rename = "MailboxInspection", deny_unknown_fields))]
pub(crate) struct Snapshot {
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
    pub received_at: Option<UtcTimestamp>,
    pub closed_at: Option<UtcTimestamp>,
    pub attempt_id: Option<ProviderAttemptId>,
    pub reported_usage: Option<MailboxUsage>,
    pub charged_dimensions: Option<MailboxResources>,
    pub input_acknowledged_at: Option<UtcTimestamp>,
    pub report_receipt: Option<ReportReceipt>,
    pub correction_receipt: Option<CorrectionReceipt>,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) enum Outcome {
    Found(Box<Snapshot>),
    NotFound,
    Incomplete,
    Denied { record_id: String, reason: String },
}

struct Projection {
    command_id: String,
    request_id: String,
    input_message_id: String,
    reservation_id: String,
    lease_epoch: i64,
    issued_at: UtcTimestamp,
    expires_at: UtcTimestamp,
    held: Json<MailboxResources>,
    state: String,
    no_reply_reason: Option<String>,
    exposed_at: Option<UtcTimestamp>,
    received_at: Option<UtcTimestamp>,
    closed_at: Option<UtcTimestamp>,
    attempt_id: Option<String>,
    observed_usage: Option<Json<MailboxUsage>>,
    charged_dimensions: Option<Json<MailboxResources>>,
    acknowledged_at: Option<UtcTimestamp>,
    report_event: Option<String>,
    accepted_epoch: Option<i64>,
    report_version: Option<i64>,
    accepted_at: Option<UtcTimestamp>,
    report_reply: Option<String>,
    correction_id: Option<String>,
    corrected_at: Option<UtcTimestamp>,
    correction_reply: Option<String>,
}

impl sqlx::FromRow<'_, PgRow> for Projection {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let timestamp = |column| crate::db::decode_utc_timestamp(row.try_get(column)?, column);
        let optional_timestamp = |column| {
            row.try_get::<Option<OffsetDateTime>, _>(column)?
                .map(|value| crate::db::decode_utc_timestamp(value, column))
                .transpose()
        };
        Ok(Self {
            command_id: row.try_get("command_id")?,
            request_id: row.try_get("request_id")?,
            input_message_id: row.try_get("input_message_id")?,
            reservation_id: row.try_get("reservation_id")?,
            lease_epoch: row.try_get("lease_epoch")?,
            issued_at: timestamp("issued_at")?,
            expires_at: timestamp("expires_at")?,
            held: row.try_get("held")?,
            state: row.try_get("state")?,
            no_reply_reason: row.try_get("no_reply_reason")?,
            exposed_at: optional_timestamp("exposed_at")?,
            received_at: optional_timestamp("received_at")?,
            closed_at: optional_timestamp("closed_at")?,
            attempt_id: row.try_get("attempt_id")?,
            observed_usage: row.try_get("observed_usage")?,
            charged_dimensions: row.try_get("charged_dimensions")?,
            acknowledged_at: optional_timestamp("acknowledged_at")?,
            report_event: row.try_get("report_event")?,
            accepted_epoch: row.try_get("accepted_epoch")?,
            report_version: row.try_get("report_version")?,
            accepted_at: optional_timestamp("accepted_at")?,
            report_reply: row.try_get("report_reply")?,
            correction_id: row.try_get("correction_id")?,
            corrected_at: optional_timestamp("corrected_at")?,
            correction_reply: row.try_get("correction_reply")?,
        })
    }
}

fn parsed<T: std::str::FromStr>(value: &str) -> Result<T, Error> {
    value.parse().map_err(|_| Error::Incomplete)
}
impl Projection {
    fn metadata(self) -> Result<Snapshot, Error> {
        let mut state = serde_json::json!({"state":self.state});
        if let Some(reason) = self.no_reply_reason {
            state["reason"] = serde_json::Value::String(reason);
        }
        let state: MailboxHandlingState =
            serde_json::from_value(state).map_err(|_| Error::Incomplete)?;
        let report_receipt = match self.report_event {
            Some(event) => {
                let epoch = self.accepted_epoch.ok_or(Error::Incomplete)?;
                let version = self.report_version.ok_or(Error::Incomplete)?;
                if epoch <= 0 || version != claim::PREPARED_CHANNEL_VERSION {
                    return Err(Error::Incomplete);
                }
                Some(ReportReceipt {
                    event_id: parsed(&event)?,
                    accepted_lease_epoch: epoch,
                    channel_version: version,
                    accepted_at: self.accepted_at.ok_or(Error::Incomplete)?,
                    reply_message_id: self
                        .report_reply
                        .map(MailboxMessageRef::new)
                        .transpose()
                        .map_err(|_| Error::Incomplete)?,
                })
            }
            None => {
                if self.accepted_epoch.is_some()
                    || self.report_version.is_some()
                    || self.accepted_at.is_some()
                    || self.report_reply.is_some()
                {
                    return Err(Error::Incomplete);
                }
                None
            }
        };
        let correction_receipt = match self.correction_id {
            Some(id) => {
                if state != (MailboxHandlingState::OutcomeUnknown {}) || report_receipt.is_none() {
                    return Err(Error::Incomplete);
                }
                Some(CorrectionReceipt {
                    correction_id: parsed(&id)?,
                    reply_message_id: MailboxMessageRef::new(
                        self.correction_reply.ok_or(Error::Incomplete)?,
                    )
                    .map_err(|_| Error::Incomplete)?,
                    recorded_at: self.corrected_at.ok_or(Error::Incomplete)?,
                })
            }
            None => {
                if self.corrected_at.is_some() {
                    return Err(Error::Incomplete);
                }
                None
            }
        };
        Ok(Snapshot {
            command_id: parsed(&self.command_id)?,
            request_id: parsed(&self.request_id)?,
            input_message_id: MailboxMessageRef::new(self.input_message_id)
                .map_err(|_| Error::Incomplete)?,
            reservation_id: parsed(&self.reservation_id)?,
            issuing_lease_epoch: self.lease_epoch,
            issued_at: self.issued_at,
            expires_at: self.expires_at,
            held: self.held.0,
            state,
            exposed_at: self.exposed_at.ok_or(Error::Incomplete)?,
            received_at: self.received_at,
            closed_at: self.closed_at,
            attempt_id: self.attempt_id.as_deref().map(parsed).transpose()?,
            reported_usage: self.observed_usage.map(|value| value.0),
            charged_dimensions: self.charged_dimensions.map(|value| value.0),
            input_acknowledged_at: self.acknowledged_at,
            report_receipt,
            correction_receipt,
        })
    }
}

pub(in crate::mailbox) async fn in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    command: MailboxCommandId,
) -> Result<Outcome, Error> {
    match claim::replay::current_handle(caller).await? {
        AuthorizationOutcome::Allowed { .. } => (),
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    }
    let tenant = caller.route().tenant_id();
    let role = caller.route().role_id();
    let node = caller.route().node_id().to_owned();
    let scoped:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_commands WHERE tenant_id=$1 AND command_id=$2 AND recipient_role=$3 AND node_id=$4)")
        .bind(tenant.to_string()).bind(command.to_string()).bind(role.to_string()).bind(&node).fetch_one(&mut **caller.transaction()?).await?;
    let mut complete = false;
    let mut row = None;
    if scoped {
        let locked:Option<String>=sqlx::query_scalar("SELECT command_id FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2 FOR SHARE")
            .bind(tenant.to_string()).bind(command.to_string()).fetch_optional(&mut **caller.transaction()?).await?;
        if locked.is_some()
            && claim::history::command_in_caller(caller, command)
                .await?
                .is_some()
        {
            complete = true;
            // Explicit metadata projection; no source/saved/reply text, token,
            // report_json or serializable permit is selected into this DTO.
            row=sqlx::query_as::<_,Projection>(
                "SELECT c.command_id,cl.request_id,c.input_message_id,c.reservation_id,c.lease_epoch,c.issued_at,c.expires_at,c.held,
                  a.state,a.no_reply_reason,a.exposed_at,a.received_at,a.closed_at,a.attempt_id,a.observed_usage,a.charged_dimensions,m.acknowledged_at,
                  r.event_id AS report_event,r.accepted_lease_epoch AS accepted_epoch,r.channel_version AS report_version,r.accepted_at,r.reply_message_id AS report_reply,
                  cor.correction_id,cor.recorded_at AS corrected_at,ans.reply_message_id AS correction_reply
                 FROM mailbox_commands c JOIN mailbox_claim_receipts cl USING(tenant_id,command_id)
                 JOIN mailbox_command_accounting a USING(tenant_id,command_id)
                 JOIN role_messages m ON(m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
                 LEFT JOIN mailbox_report_receipts r ON(r.tenant_id,r.command_id)=(c.tenant_id,c.command_id)
                 LEFT JOIN mailbox_corrections cor ON(cor.tenant_id,cor.report_event_id)=(r.tenant_id,r.event_id)
                 LEFT JOIN mailbox_answers ans ON(ans.tenant_id,ans.report_event_id)=(cor.tenant_id,cor.report_event_id)
                 WHERE c.tenant_id=$1 AND c.command_id=$2 AND c.recipient_role=$3 AND c.node_id=$4",
            ).bind(tenant.to_string()).bind(command.to_string()).bind(role.to_string()).bind(&node).fetch_optional(&mut **caller.transaction()?).await?;
        }
    }
    // H and the actual caller are checked AFTER all history/accounting waits,
    // including on absent or incomplete DATA. No stale row flag supplies H.
    match claim::replay::current_handle(caller).await? {
        AuthorizationOutcome::Allowed { .. } => (),
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    }
    if !scoped {
        return Ok(Outcome::NotFound);
    }
    if !complete {
        return Ok(Outcome::Incomplete);
    }
    let Some(row) = row else {
        return Ok(Outcome::Incomplete);
    };
    match row.metadata() {
        Ok(snapshot) => Ok(Outcome::Found(Box::new(snapshot))),
        Err(Error::Incomplete) => Ok(Outcome::Incomplete),
        Err(error) => Err(error),
    }
}

/// Historical own command lookup. A newer current lease does not rewrite the
/// issuing epoch or provide original BODY/host custody. Runner owns the actual
/// context, final credential checks and commit/uncertainty (only H audits write).
pub(crate) async fn command(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    command: MailboxCommandId,
) -> Result<Outcome, Error> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move { in_caller(&mut caller, command).await })
        })
        .await
}
