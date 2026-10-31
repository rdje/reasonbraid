//! Answered history storage, never current authority or original host proof.

use reasonbraid_core::{MailboxOutcome, MailboxReport, MAX_MAILBOX_REPORT_JSON_BYTES};
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Transaction};

use super::super::{lock_original_in_tx, Locked};
use super::history::History;
use super::{Context, Outcome, Receipt, Refusal, Stored};

pub(super) async fn history_complete(
    locked: &mut Locked<'_, '_>,
    stored: &Stored,
) -> Result<bool, sqlx::Error> {
    let history = History::from_locked(locked);
    history_complete_in_tx(locked.tx, &history, stored).await
}

pub(super) async fn history_complete_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    history: &History,
    stored: &Stored,
) -> Result<bool, sqlx::Error> {
    let (Some(reply), Some(recipient)) = (&stored.reply_message_id, &stored.reply_recipient_role)
    else {
        return Ok(false);
    };
    // Required children may be deleted by scoped cleanup. Hold the ACTUAL rows,
    // then read their joined contents separately after every possible wait.
    let child:Option<String>=sqlx::query_scalar("SELECT report_event_id FROM mailbox_answers WHERE tenant_id=$1 AND input_message_id=$2 AND recipient_role=$3 FOR SHARE")
        .bind(&history.tenant).bind(&history.input).bind(&history.recipient).fetch_optional(&mut **tx).await?;
    if child.as_deref() != Some(stored.event_id.as_str()) {
        return Ok(false);
    }
    let present:Option<String>=sqlx::query_scalar("SELECT message_id FROM role_messages WHERE tenant_id=$1 AND message_id=$2 AND recipient_role=$3 FOR SHARE")
        .bind(&history.tenant).bind(reply).bind(recipient).fetch_optional(&mut **tx).await?;
    if present.is_none() {
        return Ok(false);
    }
    let valid:bool=sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM mailbox_report_receipts r
         JOIN mailbox_command_accounting a ON (a.tenant_id,a.command_id)=(r.tenant_id,r.command_id)
         JOIN mailbox_answers ans ON (ans.tenant_id,ans.input_message_id,ans.recipient_role,ans.report_event_id)=
             (r.tenant_id,r.input_message_id,r.recipient_role,r.event_id)
         JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=(r.tenant_id,r.input_message_id,r.recipient_role)
         JOIN role_messages reply ON (reply.tenant_id,reply.message_id,reply.recipient_role)=(r.tenant_id,r.reply_message_id,r.reply_recipient_role)
         JOIN mailbox_message_lineage l ON (l.tenant_id,l.message_id,l.recipient_role)=(r.tenant_id,r.input_message_id,r.recipient_role)
         JOIN mailbox_roots root ON (root.tenant_id,root.root_message_id)=(l.tenant_id,l.root_message_id)
         WHERE r.tenant_id=$1 AND r.event_id=$2 AND r.command_id=$3
           AND r.completion_status='answered' AND r.report_json::jsonb#>>'{outcome,status}'='answer'
           AND ans.reply_message_id=r.reply_message_id AND ans.reply_recipient_role=r.reply_recipient_role
           AND ans.published_at>=r.accepted_at AND ans.published_at>=root.issued_at AND ans.published_at<root.expires_at
           AND isfinite(m.acknowledged_at) AND m.acknowledged_at>=m.created_at AND m.acknowledged_at<=r.accepted_at
           AND reply.kind='reply' AND reply.reply_to=r.input_message_id
           AND reply.sender_id=r.recipient_role AND reply.recipient_role=m.sender_id
           AND reply.body=r.report_json::jsonb#>>'{outcome,body}'
           AND isfinite(reply.created_at) AND reply.created_at>=m.created_at AND reply.created_at<m.expires_at
           AND reply.created_at<=a.closed_at AND a.closed_at<=r.accepted_at)",
    ).bind(&history.tenant).bind(&stored.event_id).bind(&history.command).fetch_one(&mut **tx).await?;
    Ok(valid)
}

/// Caller has already composed the actual reply and input ACK on THIS tx.
/// This verifies their scoped stored contents, not supplied permission flags.
/// Scope/report/audit IDs remain DATA; actual caller/node/lease/host/publication
/// authority is established independently by the controller before activation.
///
/// No pool/commit/reply/quota/ACK here. Any refused first acceptance, collision
/// or error requires WHOLE caller rollback of its provisional publication. An
/// exact Existing receipt is no permission to retain an unrelated new proposal.
#[allow(dead_code)] // Storage foundation; live controller remains child6.3.2.2.
pub(crate) async fn accept_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    context: &Context,
    report: &MailboxReport,
    reply_id: &str,
) -> Result<Outcome, sqlx::Error> {
    let refused = |reason| Ok(Outcome::Refused(reason));
    if context.lease_epoch <= 0 || context.channel_version <= 0 {
        return refused(Refusal::InvalidContext);
    }
    let canonical = serde_json::to_string(report).map_err(|_| {
        sqlx::Error::Protocol("cannot encode original mailbox answer report".into())
    })?;
    if canonical.len() > MAX_MAILBOX_REPORT_JSON_BYTES {
        return Err(sqlx::Error::Protocol(
            "original mailbox report exceeds encoded bound".into(),
        ));
    }
    let fingerprint = Sha256::digest(canonical.as_bytes()).to_vec();
    let mut locked = match lock_original_in_tx(tx, &context.scope, report.command_id).await? {
        Ok(locked) => locked,
        Err(reason) => return refused(Refusal::Accounting(reason)),
    };
    if let Some(previous) =
        super::previous_in_tx(&mut locked, context, &canonical, &fingerprint).await?
    {
        return Ok(previous);
    }
    let MailboxOutcome::Answer { body } = &report.outcome else {
        return refused(Refusal::InvalidPublication);
    };
    if !matches!(locked.current.state.as_str(), "offered" | "received") {
        return refused(Refusal::Accounting(super::super::Refusal::Closed));
    }
    let present: Option<String> = sqlx::query_scalar(
        "SELECT message_id FROM role_messages WHERE tenant_id=$1 AND message_id=$2 FOR SHARE",
    )
    .bind(&locked.tenant)
    .bind(reply_id)
    .fetch_optional(&mut **locked.tx)
    .await?;
    if present.is_none() {
        return refused(Refusal::InvalidPublication);
    }
    let usage = report
        .usage
        .as_ref()
        .map(serde_json::to_value)
        .transpose()
        .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
    // All original and reply rows are retained. A separate advancing SQL clock
    // AFTER waits fixes closure; subsequent children derive that actual value.
    // No timestamp or earlier reply metadata is accepted as a current permit.
    let closed:Option<String>=sqlx::query_scalar(
        "WITH clock AS MATERIALIZED (SELECT clock_timestamp() AS at)
         UPDATE mailbox_command_accounting a
         SET state='answered',closed_at=clock.at,attempt_id=$3,no_reply_reason=NULL,
             observed_usage=$4,charged_dimensions=mailbox_known_charge(c.held,$4)
         FROM mailbox_commands c
         JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
         JOIN mailbox_message_lineage l ON (l.tenant_id,l.message_id,l.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
         JOIN mailbox_roots root ON (root.tenant_id,root.root_message_id)=(l.tenant_id,l.root_message_id)
         JOIN role_messages reply ON reply.tenant_id=c.tenant_id AND reply.message_id=$5
         CROSS JOIN clock
         WHERE (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id) AND a.tenant_id=$1 AND a.command_id=$2
           AND a.state IN ('offered','received') AND clock.at>=a.recorded_at AND clock.at>=a.exposed_at
           AND (a.received_at IS NULL OR clock.at>=a.received_at)
           AND clock.at>=root.issued_at AND clock.at<root.expires_at
           AND isfinite(m.acknowledged_at) AND m.acknowledged_at>=m.created_at AND m.acknowledged_at<=clock.at
           AND reply.kind='reply' AND reply.reply_to=c.input_message_id AND reply.sender_id=c.recipient_role
           AND reply.recipient_role=m.sender_id AND reply.body=$6 AND isfinite(reply.created_at)
           AND reply.created_at>=m.created_at AND reply.created_at<m.expires_at AND reply.created_at<=clock.at
         RETURNING a.command_id",
    ).bind(&locked.tenant).bind(&locked.command).bind(report.attempt_id.to_string()).bind(usage).bind(reply_id).bind(body.as_str())
        .fetch_optional(&mut **locked.tx).await?;
    if closed.is_none() {
        return refused(Refusal::InvalidPublication);
    }
    let receipt:Option<Receipt>=sqlx::query_as(
        "INSERT INTO mailbox_report_receipts
         (event_id,tenant_id,command_id,input_message_id,recipient_role,node_id,
          accepted_lease_epoch,channel_version,attempt_id,report_json,report_fingerprint,
          completion_status,reply_message_id,reply_recipient_role,authz_ref,accepted_at)
         SELECT $1,c.tenant_id,c.command_id,c.input_message_id,c.recipient_role,c.node_id,
                $4,$5,a.attempt_id,$6,$7,'answered',reply.message_id,reply.recipient_role,$8,a.closed_at
         FROM mailbox_commands c JOIN mailbox_command_accounting a ON (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id)
         JOIN role_messages reply ON reply.tenant_id=c.tenant_id AND reply.message_id=$9
         WHERE c.tenant_id=$2 AND c.command_id=$3 AND a.state='answered'
         ON CONFLICT DO NOTHING
         RETURNING event_id,command_id,completion_status,accepted_lease_epoch,channel_version,accepted_at",
    ).bind(context.event.to_string()).bind(&locked.tenant).bind(&locked.command).bind(context.lease_epoch)
        .bind(context.channel_version).bind(canonical).bind(fingerprint).bind(context.authz_ref.to_string()).bind(reply_id)
        .fetch_optional(&mut **locked.tx).await?;
    let Some(receipt) = receipt else {
        return Ok(Outcome::Collision);
    };
    let answer:Option<String>=sqlx::query_scalar(
        "INSERT INTO mailbox_answers
         (tenant_id,input_message_id,recipient_role,report_event_id,reply_message_id,reply_recipient_role,authz_ref,published_at)
         SELECT tenant_id,input_message_id,recipient_role,event_id,reply_message_id,reply_recipient_role,authz_ref,accepted_at
         FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2
         ON CONFLICT DO NOTHING RETURNING report_event_id",
    ).bind(&locked.tenant).bind(context.event.to_string()).fetch_optional(&mut **locked.tx).await?;
    Ok(if answer.is_some() {
        Outcome::Recorded(receipt)
    } else {
        Outcome::Collision
    })
}

#[cfg(test)]
pub(super) mod tests;
