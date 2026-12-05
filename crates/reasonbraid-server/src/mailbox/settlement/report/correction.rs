//! Explicit saved-answer publication; original unknown execution stays unknown.

use chrono::{DateTime, Utc};
use reasonbraid_core::{
    AdministrativeEffectRecord, AdministrativeOperation, AdministrativeOutcome,
    AdministrativeReason, AdministrativeRefusal, DelegationConstraints, EventId, GrantSubject,
    MailboxNoReplyReason, MailboxOutcome, MailboxReport, TenantId, UtcTimestamp,
};
use sqlx::{postgres::PgRow, Row};

use super::super::{lock_original_in_tx, Locked, Scope};
use super::history::History;
use super::{publication, Stored};
use crate::authority::{self, transaction::GuardError, GuardMode, TenantTransaction};
use crate::messages::{send::adjudication, SendError, SendOutcome, SendRefusal};

pub(crate) struct Request<'a> {
    pub tenant: TenantId,
    pub principal: &'a GrantSubject,
    pub delegation: Option<&'a DelegationConstraints>,
    pub event: EventId,
    pub correction: EventId,
    pub reason: &'a AdministrativeReason,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Receipt {
    pub correction_id: String,
    pub report_event_id: String,
    pub reply_message_id: String,
    pub recorded_at: UtcTimestamp,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    NotFound,
    Incomplete,
    NotUnknownAnswer,
    Conflict,
    Publication(MailboxNoReplyReason),
    SendPermission,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Published(Receipt),
    Existing(Receipt),
    Denied { record_id: String, reason: String },
    Refused { record_id: String, reason: Refusal },
}
#[derive(Debug)]
pub(crate) enum Error {
    Guard(GuardError),
    Storage(sqlx::Error),
    Send(SendError),
    Source(publication::Error),
    RollbackRequired,
}
impl From<GuardError> for Error {
    fn from(value: GuardError) -> Self {
        Self::Guard(value)
    }
}
impl From<sqlx::Error> for Error {
    fn from(value: sqlx::Error) -> Self {
        Self::Storage(value)
    }
}
impl From<SendError> for Error {
    fn from(value: SendError) -> Self {
        Self::Send(value)
    }
}
impl From<publication::Error> for Error {
    fn from(value: publication::Error) -> Self {
        Self::Source(value)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Guard(e) => write!(f, "{e}"),
            Self::Storage(e) => write!(f, "{e}"),
            Self::Send(e) => write!(f, "{e:?}"),
            Self::Source(e) => write!(f, "{e}"),
            Self::RollbackRequired => {
                f.write_str("whole correction requires rollback and original-event reconciliation")
            }
        }
    }
}

async fn effect(
    context: &mut TenantTransaction<'_>,
    request: &Request<'_>,
    record: &str,
    at: UtcTimestamp,
    outcome: AdministrativeOutcome,
) -> Result<(), Error> {
    let record_id = record
        .parse()
        .map_err(|_| sqlx::Error::Protocol("invalid actual administrative decision ID".into()))?;
    let effect = AdministrativeEffectRecord {
        record_id,
        tenant_id: request.tenant,
        operation: AdministrativeOperation::MailboxSavedAnswerAdjudicate {
            report_event_id: request.event,
        },
        submitted_reason: Some(request.reason.clone()),
        outcome,
        effected_at: at,
    };
    authority::record_administrative_effect_in_tx(
        context.connection(request.tenant, GuardMode::Shared)?,
        &effect,
    )
    .await?;
    Ok(())
}
async fn refused(
    context: &mut TenantTransaction<'_>,
    request: &Request<'_>,
    record: String,
    at: DateTime<Utc>,
    reason: Refusal,
) -> Result<Outcome, Error> {
    let code = match reason {
        Refusal::NotFound => AdministrativeRefusal::NotFound,
        Refusal::SendPermission => AdministrativeRefusal::Unauthorized,
        _ => AdministrativeRefusal::InvalidTransition,
    };
    effect(
        context,
        request,
        &record,
        at.into(),
        AdministrativeOutcome::Refused {
            code,
            detail: AdministrativeReason::new(format!(
                "Saved-answer correction refused: {reason:?}"
            ))
            .expect("fixed bounded refusal"),
        },
    )
    .await?;
    Ok(Outcome::Refused {
        record_id: record,
        reason,
    })
}
fn publication_refusal(reason: SendRefusal) -> Result<Refusal, Error> {
    use MailboxNoReplyReason::*;
    Ok(match reason {
        SendRefusal::Original(reason) => Refusal::Publication(reason),
        SendRefusal::Authorization { .. } => Refusal::SendPermission,
        SendRefusal::QuotaExceeded { .. } | SendRefusal::QuotaUnconfigured { .. } => {
            Refusal::Publication(ReplyQuotaUnavailable)
        }
        SendRefusal::RecipientRetired => Refusal::Publication(RoleRetired),
        SendRefusal::RecipientMissing
        | SendRefusal::ReplyInvisible { .. }
        | SendRefusal::RecipientRefuses => Refusal::Publication(ReplyRefused),
        SendRefusal::InvalidDraft(_) => return Err(Error::RollbackRequired),
    })
}
async fn permission_refusal(
    context: &mut TenantTransaction<'_>,
    request: &Request<'_>,
    permission: adjudication::Permission,
) -> Result<Outcome, Error> {
    match permission {
        adjudication::Permission::Refused {
            administrative_ref: Some(record),
            at,
            reason,
        } => refused(context, request, record, at, publication_refusal(reason)?).await,
        adjudication::Permission::Refused {
            administrative_ref: None,
            reason: SendRefusal::Authorization { record_id, reason },
            ..
        } => Ok(Outcome::Denied { record_id, reason }),
        _ => Err(Error::RollbackRequired),
    }
}
async fn refuse_current(
    context: &mut TenantTransaction<'_>,
    request: &Request<'_>,
    reason: Refusal,
) -> Result<Outcome, Error> {
    match adjudication::check_permissions_in_tx(
        context,
        request.tenant,
        request.principal,
        request.delegation,
    )
    .await?
    {
        adjudication::Permission::Allowed {
            administrative_ref,
            at,
        } => refused(context, request, administrative_ref, at, reason).await,
        denied => permission_refusal(context, request, denied).await,
    }
}

struct Correction {
    correction_id: String,
    report_event_id: String,
    authz_ref: String,
    submitted_reason: String,
    recorded_at: UtcTimestamp,
}

impl sqlx::FromRow<'_, PgRow> for Correction {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            correction_id: row.try_get("correction_id")?,
            report_event_id: row.try_get("report_event_id")?,
            authz_ref: row.try_get("authz_ref")?,
            submitted_reason: row.try_get("submitted_reason")?,
            recorded_at: crate::db::decode_utc_timestamp(
                row.try_get("recorded_at")?,
                "recorded_at",
            )?,
        })
    }
}
#[derive(sqlx::FromRow)]
struct Answer {
    report_event_id: String,
    reply_message_id: String,
    reply_recipient_role: String,
    authz_ref: String,
}
async fn history_complete(
    locked: &mut Locked<'_, '_>,
    stored: &Stored,
    correction: &Correction,
    answer: &Answer,
) -> Result<bool, sqlx::Error> {
    let history = History::from_locked(locked);
    history_complete_in_tx(locked.tx, &history, stored, correction, answer).await
}

async fn history_complete_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    history: &History,
    stored: &Stored,
    correction: &Correction,
    answer: &Answer,
) -> Result<bool, sqlx::Error> {
    // Retain each ACTUAL required row, then validate joined contents freshly.
    let reply:Option<String>=sqlx::query_scalar("SELECT message_id FROM role_messages WHERE tenant_id=$1 AND message_id=$2 AND recipient_role=$3 FOR SHARE")
        .bind(&history.tenant).bind(&answer.reply_message_id).bind(&answer.reply_recipient_role).fetch_optional(&mut **tx).await?;
    if reply.is_none() {
        return Ok(false);
    }
    sqlx::query("SELECT record_id FROM authorization_records WHERE tenant_id=$1 AND record_id IN ($2,$3) FOR SHARE")
        .bind(&history.tenant).bind(&correction.authz_ref).bind(&answer.authz_ref).fetch_all(&mut **tx).await?;
    sqlx::query("SELECT record_id FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2 FOR SHARE")
        .bind(&history.tenant).bind(&correction.authz_ref).fetch_all(&mut **tx).await?;
    let operation = serde_json::to_value(AdministrativeOperation::MailboxSavedAnswerAdjudicate {
        report_event_id: stored
            .event_id
            .parse()
            .map_err(|_| sqlx::Error::Protocol("invalid stored original report ID".into()))?,
    })
    .map_err(|_| sqlx::Error::Protocol("cannot encode correction operation".into()))?;
    let applied = serde_json::to_value(AdministrativeOutcome::Applied {})
        .map_err(|_| sqlx::Error::Protocol("cannot encode applied outcome".into()))?;
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_corrections c
        JOIN mailbox_report_receipts r ON (r.tenant_id,r.event_id)=(c.tenant_id,c.report_event_id)
        JOIN mailbox_answers ans ON (ans.tenant_id,ans.input_message_id,ans.recipient_role,ans.report_event_id)=(r.tenant_id,r.input_message_id,r.recipient_role,r.event_id)
        JOIN role_messages input ON (input.tenant_id,input.message_id,input.recipient_role)=(r.tenant_id,r.input_message_id,r.recipient_role)
        JOIN role_messages reply ON (reply.tenant_id,reply.message_id,reply.recipient_role)=(ans.tenant_id,ans.reply_message_id,ans.reply_recipient_role)
        JOIN mailbox_message_lineage l ON (l.tenant_id,l.message_id,l.recipient_role)=(r.tenant_id,r.input_message_id,r.recipient_role)
        JOIN mailbox_roots root ON (root.tenant_id,root.root_message_id)=(l.tenant_id,l.root_message_id)
        JOIN authorization_records admin ON (admin.tenant_id,admin.record_id)=(c.tenant_id,c.authz_ref)
        JOIN authorization_records send ON (send.tenant_id,send.record_id)=(ans.tenant_id,ans.authz_ref)
        JOIN administrative_effects e ON (e.tenant_id,e.record_id)=(admin.tenant_id,admin.record_id)
        WHERE c.tenant_id=$1 AND c.correction_id=$2 AND r.event_id=$3
          AND r.completion_status='outcome_unknown' AND r.reply_message_id IS NULL AND r.reply_recipient_role IS NULL
          AND c.input_message_id=r.input_message_id AND c.recipient_role=r.recipient_role
          AND reply.sender_id=r.recipient_role AND reply.recipient_role=input.sender_id
          AND reply.kind='reply' AND reply.reply_to=r.input_message_id
          AND reply.idempotency_key=$4 AND reply.body=r.report_json::jsonb#>>'{outcome,body}'
          AND isfinite(reply.created_at) AND input.created_at<=reply.created_at AND reply.created_at<input.expires_at
          AND reply.created_at>=r.accepted_at AND reply.created_at=ans.published_at
          AND ans.published_at>=root.issued_at AND ans.published_at<root.expires_at
          AND input.acknowledged_at=reply.created_at AND isfinite(input.acknowledged_at)
          AND c.recorded_at=ans.published_at AND c.recorded_at>=r.accepted_at
          AND admin.action='tenant_admin' AND admin.decision='allowed' AND admin.target_kind='tenant' AND admin.target_tenant=c.tenant_id
          AND send.action='message_send' AND send.decision='allowed' AND send.target_kind='tenant' AND send.target_tenant=c.tenant_id
          AND admin.actor=send.actor AND admin.decided_at=reply.created_at AND send.decided_at=reply.created_at
          AND e.operation=$5 AND e.outcome=$6 AND e.submitted_reason=c.submitted_reason AND e.effected_at=c.recorded_at)")
        .bind(&history.tenant).bind(&correction.correction_id).bind(&stored.event_id).bind(format!("mailbox-reply:{}",history.command)).bind(operation).bind(applied)
        .fetch_one(&mut **tx).await
}

/// Without represented publication, an unknown original remains full-held.
/// Once either child is represented, require both and their original Applied
/// effect. These checks establish structure, never today's admin/Send authority.
pub(super) async fn history_for_report_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    history: &History,
    stored: &Stored,
) -> Result<bool, sqlx::Error> {
    let correction: Option<Correction> = sqlx::query_as(
        "SELECT correction_id,report_event_id,authz_ref,submitted_reason,recorded_at FROM mailbox_corrections WHERE tenant_id=$1 AND report_event_id=$2 FOR SHARE",
    ).bind(&history.tenant).bind(&stored.event_id).fetch_optional(&mut **tx).await?;
    let answer: Option<Answer> = sqlx::query_as(
        "SELECT report_event_id,reply_message_id,reply_recipient_role,authz_ref FROM mailbox_answers WHERE tenant_id=$1 AND input_message_id=$2 AND recipient_role=$3 FOR SHARE",
    ).bind(&history.tenant).bind(&history.input).bind(&history.recipient).fetch_optional(&mut **tx).await?;
    match (correction, answer) {
        (None, None) => Ok(true),
        (Some(correction), Some(answer))
            if history.state == "outcome_unknown"
                && correction.report_event_id == stored.event_id
                && answer.report_event_id == stored.event_id =>
        {
            history_complete_in_tx(tx, history, stored, &correction, &answer).await
        }
        _ => Ok(false),
    }
}

/// Actual principal/delegation must come from independently authenticated caller
/// context. Stored original IDs select DATA, never an authenticated principal or
/// recreated host/attempt. No pool/commit; Error requires WHOLE caller rollback.
/// Commit uncertainty remains GuardError::Commit/CommitDeadline. Reconcile the
/// SAME correction/original event; this function never changes unknown execution.
#[allow(dead_code)] // Private service; authenticated route and activation remain later.
pub(crate) async fn publish_in_tx(
    context: &mut TenantTransaction<'_>,
    request: &Request<'_>,
) -> Result<Outcome, Error> {
    // Independent actual permission before even looking up the target. This is
    // an early snapshot only; EVERY final publication/replay/refusal checks anew.
    let initial = adjudication::check_permissions_in_tx(
        context,
        request.tenant,
        request.principal,
        request.delegation,
    )
    .await?;
    if !matches!(initial, adjudication::Permission::Allowed { .. }) {
        return permission_refusal(context, request, initial).await;
    }
    let tx = context.transaction(request.tenant, GuardMode::Shared)?;
    let target: Option<(String, String)> = sqlx::query_as(
        "SELECT command_id,node_id FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2",
    )
    .bind(request.tenant.to_string())
    .bind(request.event.to_string())
    .fetch_optional(&mut **tx)
    .await?;
    let Some((command, node)) = target else {
        return refuse_current(context, request, Refusal::NotFound).await;
    };
    let invalid = |_| sqlx::Error::Protocol("invalid stored original identity".into());
    let scope = Scope {
        tenant: request.tenant,
        node: node.parse().map_err(invalid)?,
    };
    let mut locked =
        match lock_original_in_tx(tx, &scope, command.parse().map_err(invalid)?).await? {
            Ok(locked) => locked,
            Err(_) => return refuse_current(context, request, Refusal::Incomplete).await,
        };
    let stored:Option<Stored>=sqlx::query_as("SELECT event_id,command_id,input_message_id,recipient_role,node_id,accepted_lease_epoch,channel_version,attempt_id,report_json,report_fingerprint,completion_status,reply_message_id,reply_recipient_role,accepted_at FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2 FOR SHARE")
        .bind(&locked.tenant).bind(request.event.to_string()).fetch_optional(&mut **locked.tx).await?;
    let Some(stored) = stored else {
        return refuse_current(context, request, Refusal::Incomplete).await;
    };
    if !super::original_valid(&locked, &stored) {
        return refuse_current(context, request, Refusal::Incomplete).await;
    }
    let report = MailboxReport::from_json_slice(stored.report_json.as_bytes())
        .map_err(|_| sqlx::Error::Protocol("invalid stored canonical report".into()))?;
    let MailboxOutcome::Answer { body } = report.outcome else {
        return refuse_current(context, request, Refusal::NotUnknownAnswer).await;
    };
    if stored.completion_status != "outcome_unknown" {
        return refuse_current(context, request, Refusal::NotUnknownAnswer).await;
    }
    let represented = request
        .delegation
        .map(|d| &d.on_behalf_of)
        .unwrap_or(request.principal);
    if represented.id_string() != locked.route.recipient_role {
        return Err(GuardError::ScopeMismatch.into());
    }
    let correction:Option<Correction>=sqlx::query_as("SELECT correction_id,report_event_id,authz_ref,submitted_reason,recorded_at FROM mailbox_corrections WHERE tenant_id=$1 AND report_event_id=$2 FOR SHARE")
        .bind(&locked.tenant).bind(&stored.event_id).fetch_optional(&mut **locked.tx).await?;
    let answer:Option<Answer>=sqlx::query_as("SELECT report_event_id,reply_message_id,reply_recipient_role,authz_ref FROM mailbox_answers WHERE tenant_id=$1 AND input_message_id=$2 AND recipient_role=$3 FOR SHARE")
        .bind(&locked.tenant).bind(&locked.route.input_message_id).bind(&locked.route.recipient_role).fetch_optional(&mut **locked.tx).await?;
    if correction.is_some() || answer.is_some() {
        let (Some(correction), Some(answer)) = (correction, answer) else {
            return refuse_current(context, request, Refusal::Incomplete).await;
        };
        if !history_complete(&mut locked, &stored, &correction, &answer).await? {
            return refuse_current(context, request, Refusal::Incomplete).await;
        }
        if correction.correction_id != request.correction.to_string()
            || correction.submitted_reason != request.reason.as_str()
            || answer.report_event_id != stored.event_id
            || correction.report_event_id != stored.event_id
        {
            return refuse_current(context, request, Refusal::Conflict).await;
        }
        // No source applicability/ACK gate invalidates complete historical
        // publication. Current actual caller/admin/Send still checked after all
        // history and sender-quota waits; no new send/ACK/quota use on replay.
        crate::quota::lock_sender_in_tx(locked.tx, &locked.tenant, &locked.route.recipient_role)
            .await?;
        let receipt = Receipt {
            correction_id: correction.correction_id,
            report_event_id: correction.report_event_id,
            reply_message_id: answer.reply_message_id,
            recorded_at: correction.recorded_at,
        };
        match adjudication::check_permissions_in_tx(
            context,
            request.tenant,
            request.principal,
            request.delegation,
        )
        .await?
        {
            adjudication::Permission::Allowed {
                administrative_ref,
                at,
            } => {
                effect(
                    context,
                    request,
                    &administrative_ref,
                    at.into(),
                    AdministrativeOutcome::NoOp {
                        detail: AdministrativeReason::new(
                            "Original saved answer correction already published",
                        )
                        .expect("bounded detail"),
                    },
                )
                .await?;
                return Ok(Outcome::Existing(receipt));
            }
            denied => return permission_refusal(context, request, denied).await,
        }
    }
    let Some(source) = publication::Original::from_locked(request.tenant, &mut locked).await?
    else {
        return refuse_current(
            context,
            request,
            Refusal::Publication(MailboxNoReplyReason::ReplyRefused),
        )
        .await;
    };
    let draft = source.draft(body.as_str());
    let sent = adjudication::send_original_in_tx(
        context,
        request.tenant,
        request.principal,
        request.delegation,
        &source,
        &draft,
    )
    .await?;
    let (message, at, send_ref, admin_ref) = match sent {
        SendOutcome::Inserted {
            message,
            at,
            authz_ref,
            administrative_ref: Some(admin_ref),
        } => (message, at, authz_ref, admin_ref),
        SendOutcome::AdjudicatedRefusal {
            administrative_ref,
            at,
            reason,
        } => {
            return refused(
                context,
                request,
                administrative_ref,
                at,
                publication_refusal(reason)?,
            )
            .await
        }
        SendOutcome::Refused(SendRefusal::Authorization { record_id, reason }) => {
            return Ok(Outcome::Denied { record_id, reason })
        }
        SendOutcome::Existing {
            administrative_ref: Some(administrative_ref),
            at,
            ..
        } => {
            return refused(
                context,
                request,
                administrative_ref,
                at,
                Refusal::Publication(MailboxNoReplyReason::ReplyRefused),
            )
            .await
        }
        SendOutcome::Existing { .. } | SendOutcome::KeyConflict { .. } => {
            return Err(Error::RollbackRequired)
        }
        _ => return Err(Error::RollbackRequired),
    };
    let at = UtcTimestamp::from(at);
    let tx = context.transaction(request.tenant, GuardMode::Shared)?;
    let ack=sqlx::query("UPDATE role_messages SET acknowledged_at=$4 WHERE tenant_id=$1 AND message_id=$2 AND recipient_role=$3 AND acknowledged_at IS NULL AND created_at<=$4 AND $4<expires_at")
        .bind(request.tenant.to_string()).bind(&stored.input_message_id).bind(&stored.recipient_role)
        .bind(crate::db::encode_utc_timestamp(at)?).execute(&mut **tx).await?;
    if ack.rows_affected() != 1 {
        return Err(Error::RollbackRequired);
    }
    let answer=sqlx::query("INSERT INTO mailbox_answers (tenant_id,input_message_id,recipient_role,report_event_id,reply_message_id,reply_recipient_role,authz_ref,published_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING")
        .bind(request.tenant.to_string()).bind(&stored.input_message_id).bind(&stored.recipient_role).bind(&stored.event_id).bind(&message.message_id).bind(&message.recipient_role).bind(send_ref)
        .bind(crate::db::encode_utc_timestamp(at)?).execute(&mut **tx).await?;
    if answer.rows_affected() != 1 {
        return Err(Error::RollbackRequired);
    }
    let correction=sqlx::query("INSERT INTO mailbox_corrections (correction_id,tenant_id,report_event_id,input_message_id,recipient_role,authz_ref,submitted_reason,recorded_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING")
        .bind(request.correction.to_string()).bind(request.tenant.to_string()).bind(&stored.event_id).bind(&stored.input_message_id).bind(&stored.recipient_role).bind(&admin_ref).bind(request.reason.as_str())
        .bind(crate::db::encode_utc_timestamp(at)?).execute(&mut **tx).await?;
    if correction.rows_affected() != 1 {
        return Err(Error::RollbackRequired);
    }
    effect(
        context,
        request,
        &admin_ref,
        at,
        AdministrativeOutcome::Applied {},
    )
    .await?;
    Ok(Outcome::Published(Receipt {
        correction_id: request.correction.to_string(),
        report_event_id: stored.event_id,
        reply_message_id: message.message_id,
        recorded_at: at,
    }))
}

pub(crate) mod guarded;

#[cfg(test)]
pub(crate) mod tests;
