//! Atomic original report acceptance DATA; authenticated completion is later.

use chrono::{DateTime, Utc};
use reasonbraid_core::{
    AuthorizationRecordId, EventId, MailboxReport, MAX_MAILBOX_REPORT_JSON_BYTES,
};
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Transaction};

use super::{lock_original_in_tx, Disposition, Outcome as AccountingOutcome, Scope};

/// Caller-derived transport/audit data, never proof of current node, lease,
/// original local binding or actual original host completion. The authenticated
/// caller must establish those premises after waits and before committing.
pub(crate) struct Context {
    pub scope: Scope,
    pub event: EventId,
    pub lease_epoch: i64,
    pub channel_version: i64,
    pub authz_ref: AuthorizationRecordId,
}

/// Fixed stored acceptance metadata; no body, execution or publication permit.
#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct Receipt {
    pub event_id: String,
    pub command_id: String,
    pub completion_status: String,
    pub accepted_lease_epoch: i64,
    pub channel_version: i64,
    pub accepted_at: DateTime<Utc>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    InvalidContext,
    InvalidPublication,
    Conflict,
    Incomplete,
    Accounting(super::Refusal),
}

#[must_use = "handle the receipt or rollback the entire transaction on collision"]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Recorded(Receipt),
    Existing(Receipt),
    Refused(Refusal),
    /// A unique event collision can follow provisional closure. Caller MUST
    /// roll back this entire transaction before reconciliation, never commit it.
    Collision,
}

#[derive(sqlx::FromRow)]
struct Stored {
    event_id: String,
    command_id: String,
    input_message_id: String,
    recipient_role: String,
    node_id: String,
    accepted_lease_epoch: i64,
    channel_version: i64,
    attempt_id: String,
    report_json: String,
    report_fingerprint: Vec<u8>,
    completion_status: String,
    reply_message_id: Option<String>,
    reply_recipient_role: Option<String>,
    accepted_at: DateTime<Utc>,
}

impl Stored {
    fn metadata(self) -> Receipt {
        Receipt {
            event_id: self.event_id,
            command_id: self.command_id,
            completion_status: self.completion_status,
            accepted_lease_epoch: self.accepted_lease_epoch,
            channel_version: self.channel_version,
            accepted_at: self.accepted_at,
        }
    }
}

/// Structural original DATA validity only, never current caller or host proof.
fn original_valid(locked: &super::Locked<'_, '_>, stored: &Stored) -> bool {
    let decoded = MailboxReport::from_json_slice(stored.report_json.as_bytes()).ok();
    let stored_canonical = decoded
        .as_ref()
        .and_then(|value| serde_json::to_string(value).ok());
    if stored_canonical.as_deref() != Some(stored.report_json.as_str())
        || Sha256::digest(stored.report_json.as_bytes()).to_vec() != stored.report_fingerprint
        || stored.command_id != locked.command
        || stored.input_message_id != locked.route.input_message_id
        || stored.recipient_role != locked.route.recipient_role
        || stored.node_id != locked.node
        || stored.completion_status != locked.current.state
        || !matches!(
            stored.completion_status.as_str(),
            "answered" | "closed_no_reply" | "outcome_unknown"
        )
        || locked.current.attempt_id.as_deref() != Some(stored.attempt_id.as_str())
        || !locked
            .current
            .closed_at
            .is_some_and(|at| stored.accepted_at >= at)
        || (stored.completion_status != "answered"
            && (stored.reply_message_id.is_some() || stored.reply_recipient_role.is_some()))
    {
        return false;
    }
    true
}

async fn previous_in_tx(
    locked: &mut super::Locked<'_, '_>,
    context: &Context,
    canonical: &str,
    fingerprint: &[u8],
) -> Result<Option<Outcome>, sqlx::Error> {
    let refused = |reason| Ok(Some(Outcome::Refused(reason)));
    // Fresh after every original-row wait, never a snapshot captured before one.
    let previous: Option<Stored> = sqlx::query_as(
        "SELECT event_id,command_id,input_message_id,recipient_role,node_id,
                accepted_lease_epoch,channel_version,attempt_id,report_json,
                report_fingerprint,completion_status,reply_message_id,reply_recipient_role,accepted_at
         FROM mailbox_report_receipts WHERE tenant_id=$1 AND command_id=$2 FOR SHARE",
    ).bind(&locked.tenant).bind(&locked.command).fetch_optional(&mut **locked.tx).await?;
    if let Some(previous) = previous {
        if !original_valid(locked, &previous) {
            return refused(Refusal::Incomplete);
        }
        if previous.completion_status == "answered"
            && !answered::history_complete(locked, &previous).await?
        {
            return refused(Refusal::Incomplete);
        }
        if previous.event_id != context.event.to_string()
            || previous.channel_version != context.channel_version
            || previous.report_json != canonical
            || previous.report_fingerprint.as_slice() != fingerprint
        {
            return refused(Refusal::Conflict);
        }
        return Ok(Some(Outcome::Existing(previous.metadata())));
    }
    Ok(None)
}

/// Call before lower locks, using the same order as original accounting.
/// Canonical bounded typed JSON and SHA-256 identify original content. Exact
/// replay precedes any mutation and preserves its first acceptance, including
/// when carried by a newer current lease. No permission follows from that data.
/// Caller owns the actual proof checks and atomic commit/rollback. Collision or
/// storage failure requires whole-transaction rollback. No reply/input ACK.
pub(crate) async fn accept_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    context: &Context,
    report: &MailboxReport,
    disposition: Disposition,
) -> Result<Outcome, sqlx::Error> {
    let refused = |reason| Ok(Outcome::Refused(reason));
    if context.lease_epoch <= 0 || context.channel_version <= 0 {
        return refused(Refusal::InvalidContext);
    }
    let canonical = serde_json::to_string(report)
        .map_err(|_| sqlx::Error::Protocol("cannot encode original mailbox report".into()))?;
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
    if let Some(previous) = previous_in_tx(&mut locked, context, &canonical, &fingerprint).await? {
        return Ok(previous);
    }
    if !matches!(
        locked.current.state.as_str(),
        "offered" | "received" | "reserved"
    ) {
        return refused(Refusal::Incomplete);
    }
    // Own the immutable originals before consuming the actual locked object.
    let tenant = locked.tenant.clone();
    let command = locked.command.clone();
    let input = locked.route.input_message_id.clone();
    let recipient = locked.route.recipient_role.clone();
    let node = locked.node.clone();
    let closed = match locked.close(report, disposition).await? {
        AccountingOutcome::Applied(closed) => closed,
        AccountingOutcome::Refused(reason) => return refused(Refusal::Accounting(reason)),
    };
    let receipt: Option<Receipt> = sqlx::query_as(
        "INSERT INTO mailbox_report_receipts
         (event_id,tenant_id,command_id,input_message_id,recipient_role,node_id,
          accepted_lease_epoch,channel_version,attempt_id,report_json,report_fingerprint,
          completion_status,authz_ref,accepted_at)
         VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,clock_timestamp())
         ON CONFLICT DO NOTHING
         RETURNING event_id,command_id,completion_status,accepted_lease_epoch,channel_version,accepted_at",
    ).bind(context.event.to_string()).bind(tenant).bind(command).bind(input).bind(recipient).bind(node)
        .bind(context.lease_epoch).bind(context.channel_version).bind(report.attempt_id.to_string())
        .bind(canonical).bind(fingerprint).bind(closed.state).bind(context.authz_ref.to_string())
        .fetch_optional(&mut **tx).await?;
    Ok(match receipt {
        Some(receipt) => Outcome::Recorded(receipt),
        None => Outcome::Collision,
    })
}

#[cfg(test)]
pub(in crate::mailbox) mod tests;

#[cfg(test)]
mod correction_tests;

pub(crate) mod adjudication;

pub(crate) mod answered;
pub(crate) mod completion;
pub(crate) mod publication;

pub(crate) mod correction;
