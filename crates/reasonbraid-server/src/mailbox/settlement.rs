//! Original terminal accounting, not authenticated completion or publication.

use reasonbraid_core::{
    MailboxCommandId, MailboxNoReplyReason, MailboxOutcome, MailboxReport, TenantId, UtcTimestamp,
};
use serde_json::Value;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};

use super::ExecutionNodeKey;
use crate::authority::{self, GuardMode};

pub(crate) mod preproducer;

/// Trusted-caller scope data. The caller must separately establish current node
/// credentials, lease, original site binding and original completion/custody.
pub(crate) struct Scope {
    pub tenant: TenantId,
    pub node: ExecutionNodeKey,
}

/// A server decision, not a report field or proof that a live gate was checked.
#[derive(Clone, Copy)]
pub(crate) enum Disposition {
    ReportOnly,
    CannotPublish(MailboxNoReplyReason),
    /// Preserve a saved original result as full-held unknown. This supplies no
    /// completion proof, credit or publication authority for the saved answer.
    CompletionUncertain,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    NotFound,
    Incomplete,
    NotExposed,
    Closed,
    PublicationRequired,
    InvalidDisposition,
    ClockBeforeHistory,
}

/// SQL readback only. A known charge requires its matching terminal receipt
/// before the ledger grants credit; the caller must compose it in this same tx.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Closed {
    pub command_id: String,
    pub state: String,
    pub closed_at: UtcTimestamp,
    pub attempt_id: String,
    pub no_reply_reason: Option<String>,
    pub observed_usage: Option<Value>,
    pub charged_dimensions: Option<Value>,
}

impl sqlx::FromRow<'_, PgRow> for Closed {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            command_id: row.try_get("command_id")?,
            state: row.try_get("state")?,
            closed_at: crate::db::decode_utc_timestamp(row.try_get("closed_at")?, "closed_at")?,
            attempt_id: row.try_get("attempt_id")?,
            no_reply_reason: row.try_get("no_reply_reason")?,
            observed_usage: row.try_get("observed_usage")?,
            charged_dimensions: row.try_get("charged_dimensions")?,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Applied(Closed),
    Refused(Refusal),
}

#[derive(sqlx::FromRow)]
struct Route {
    input_message_id: String,
    recipient_role: String,
    root_message_id: Option<String>,
}

struct Current {
    state: String,
    attempt_id: Option<String>,
    closed_at: Option<UtcTimestamp>,
    valid: bool,
    parents_present: bool,
    root_message_id: Option<String>,
}

impl sqlx::FromRow<'_, PgRow> for Current {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            state: row.try_get("state")?,
            attempt_id: row.try_get("attempt_id")?,
            closed_at: row
                .try_get::<Option<time::OffsetDateTime>, _>("closed_at")?
                .map(|at| crate::db::decode_utc_timestamp(at, "closed_at"))
                .transpose()?,
            valid: row.try_get("valid")?,
            parents_present: row.try_get("parents_present")?,
            root_message_id: row.try_get("root_message_id")?,
        })
    }
}

fn decision(
    report: &MailboxReport,
    disposition: Disposition,
) -> Result<(&'static str, Option<&'static str>), Refusal> {
    use MailboxNoReplyReason::*;
    match (&report.outcome, disposition) {
        (_, Disposition::CompletionUncertain) => Ok(("outcome_unknown", None)),
        (MailboxOutcome::OutcomeUnknown { .. }, Disposition::ReportOnly) => {
            Ok(("outcome_unknown", None))
        }
        (MailboxOutcome::KnownFailure { .. }, Disposition::ReportOnly) => {
            Ok(("closed_no_reply", Some("known_failure")))
        }
        (MailboxOutcome::Nonpublishable { .. }, Disposition::ReportOnly) => {
            Ok(("closed_no_reply", Some("nonpublishable")))
        }
        (MailboxOutcome::Answer { .. }, Disposition::CannotPublish(reason)) => {
            let reason = match reason {
                InputExpired => "input_expired",
                AuthorityRevoked => "authority_revoked",
                PolicyChanged => "policy_changed",
                RoleRetired => "role_retired",
                ReplyRefused => "reply_refused",
                InputAcknowledged => "input_acknowledged",
                ReplyQuotaUnavailable => "reply_quota_unavailable",
                KnownFailure | Nonpublishable => return Err(Refusal::InvalidDisposition),
            };
            Ok(("closed_no_reply", Some(reason)))
        }
        (MailboxOutcome::Answer { .. }, Disposition::ReportOnly) => {
            Err(Refusal::PublicationRequired)
        }
        _ => Err(Refusal::InvalidDisposition),
    }
}

/// Call before lower row locks: actual Shared tenant, recipient allocation,
/// original root, source, logical handling, then accounting. Read current joined
/// history separately AFTER every wait. Expiry/revocation can prevent a reply,
/// but do not discard actual original consumption or release unknown holds.
///
/// This primitive neither verifies original host completion nor commits, ACKs,
/// publishes, stores a report receipt or authorizes a new attempt. A terminal
/// state is not a fingerprint-matched replay; callers reconcile receipts first.
pub(crate) async fn close_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    scope: &Scope,
    report: &MailboxReport,
    disposition: Disposition,
) -> Result<Outcome, sqlx::Error> {
    if let Err(reason) = decision(report, disposition) {
        return Ok(Outcome::Refused(reason));
    }
    match lock_original_in_tx(tx, scope, report.command_id).await? {
        Ok(locked) => locked.close(report, disposition).await,
        Err(reason) => Ok(Outcome::Refused(reason)),
    }
}

/// The actual retained transaction/locks, not a DTO, credential or host proof.
struct Locked<'scope, 'connection> {
    tx: &'scope mut Transaction<'connection, Postgres>,
    tenant: String,
    node: String,
    command: String,
    route: Route,
    current: Current,
}

async fn lock_original_in_tx<'scope, 'connection>(
    tx: &'scope mut Transaction<'connection, Postgres>,
    scope: &Scope,
    command: MailboxCommandId,
) -> Result<Result<Locked<'scope, 'connection>, Refusal>, sqlx::Error> {
    let refused = |reason| Ok(Err(reason));
    let tenant = scope.tenant.to_string();
    let node = scope.node.to_string();
    let command = command.to_string();
    authority::transaction::acquire_in_tx(tx, scope.tenant, GuardMode::Shared).await?;
    let route: Option<Route> = sqlx::query_as(
        "SELECT c.input_message_id,c.recipient_role,l.root_message_id
         FROM mailbox_commands c LEFT JOIN mailbox_message_lineage l
           ON (l.tenant_id,l.message_id,l.recipient_role)=
              (c.tenant_id,c.input_message_id,c.recipient_role)
         WHERE c.tenant_id=$1 AND c.command_id=$2 AND c.node_id=$3",
    )
    .bind(&tenant)
    .bind(&command)
    .bind(&node)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(route) = route else {
        return refused(Refusal::NotFound);
    };
    let Some(root) = &route.root_message_id else {
        return refused(Refusal::Incomplete);
    };
    let allocation: Option<String> = sqlx::query_scalar(
        "SELECT recipient_role FROM mailbox_allocations
         WHERE tenant_id=$1 AND recipient_role=$2 FOR UPDATE",
    )
    .bind(&tenant)
    .bind(&route.recipient_role)
    .fetch_optional(&mut **tx)
    .await?;
    if allocation.is_none() {
        return refused(Refusal::Incomplete);
    }
    let locked_root: Option<String> = sqlx::query_scalar(
        "SELECT root_message_id FROM mailbox_roots WHERE tenant_id=$1 AND root_message_id=$2 FOR UPDATE",
    ).bind(&tenant).bind(root).fetch_optional(&mut **tx).await?;
    if locked_root.is_none() {
        return refused(Refusal::Incomplete);
    }
    let source: Option<String> = sqlx::query_scalar(
        "SELECT message_id FROM role_messages WHERE tenant_id=$1 AND message_id=$2 AND recipient_role=$3 FOR UPDATE",
    ).bind(&tenant).bind(&route.input_message_id).bind(&route.recipient_role).fetch_optional(&mut **tx).await?;
    if source.is_none() {
        return refused(Refusal::Incomplete);
    }
    let handling: Option<String> = sqlx::query_scalar(
        "SELECT input_message_id FROM mailbox_handlings WHERE tenant_id=$1 AND input_message_id=$2 AND recipient_role=$3 FOR UPDATE",
    ).bind(&tenant).bind(&route.input_message_id).bind(&route.recipient_role).fetch_optional(&mut **tx).await?;
    if handling.is_none() {
        return refused(Refusal::Incomplete);
    }
    let accounting: Option<String> = sqlx::query_scalar(
        "SELECT command_id FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2 FOR UPDATE",
    ).bind(&tenant).bind(&command).fetch_optional(&mut **tx).await?;
    if accounting.is_none() {
        return refused(Refusal::Incomplete);
    }
    let current: Option<Current> = sqlx::query_as(
        "SELECT a.state,a.attempt_id,a.closed_at,mailbox_accounting_row_valid(a,c) AS valid,l.root_message_id,
                (m.message_id IS NOT NULL AND h.input_message_id IS NOT NULL
                 AND p.policy_version IS NOT NULL) AS parents_present
         FROM mailbox_commands c JOIN mailbox_command_accounting a
           ON (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id)
         LEFT JOIN mailbox_message_lineage l
           ON (l.tenant_id,l.message_id,l.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
         LEFT JOIN role_messages m
           ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
         LEFT JOIN mailbox_handlings h
           ON (h.tenant_id,h.input_message_id,h.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
         LEFT JOIN mailbox_policy_versions p
           ON (p.tenant_id,p.recipient_role,p.policy_version)=(c.tenant_id,c.recipient_role,c.policy_version)
         WHERE c.tenant_id=$1 AND c.command_id=$2 AND c.node_id=$3",
    ).bind(&tenant).bind(&command).bind(&node).fetch_optional(&mut **tx).await?;
    let Some(current) = current else {
        return refused(Refusal::Incomplete);
    };
    if !current.valid || !current.parents_present || current.root_message_id.as_ref() != Some(root)
    {
        return refused(Refusal::Incomplete);
    }
    Ok(Ok(Locked {
        tx,
        tenant,
        node,
        command,
        route,
        current,
    }))
}

impl Locked<'_, '_> {
    async fn close(
        self,
        report: &MailboxReport,
        disposition: Disposition,
    ) -> Result<Outcome, sqlx::Error> {
        let refused = |reason| Ok(Outcome::Refused(reason));
        let (state, reason) = match decision(report, disposition) {
            Ok(value) => value,
            Err(reason) => return refused(reason),
        };
        let Self {
            tx,
            tenant,
            command,
            current,
            ..
        } = self;
        if report.command_id.to_string() != command {
            return refused(Refusal::NotFound);
        }
        if current.state == "reserved" {
            return refused(Refusal::NotExposed);
        }
        if !matches!(current.state.as_str(), "offered" | "received") {
            return refused(Refusal::Closed);
        }
        let usage = report
            .usage
            .as_ref()
            .map(serde_json::to_value)
            .transpose()
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        let closed: Option<Closed> = sqlx::query_as(
            "WITH closure_clock AS MATERIALIZED (SELECT clock_timestamp() AS at)
         UPDATE mailbox_command_accounting a
         SET state=$3,closed_at=closure_clock.at,attempt_id=$4,no_reply_reason=$5,
             observed_usage=$6,charged_dimensions=CASE WHEN $3='outcome_unknown'
                 THEN NULL ELSE mailbox_known_charge(c.held,$6) END
         FROM mailbox_commands c CROSS JOIN closure_clock
         WHERE (c.tenant_id,c.command_id)=(a.tenant_id,a.command_id)
           AND a.tenant_id=$1 AND a.command_id=$2 AND a.state IN ('offered','received')
           AND closure_clock.at>=a.recorded_at AND closure_clock.at>=a.exposed_at
           AND (a.received_at IS NULL OR closure_clock.at>=a.received_at)
         RETURNING a.command_id,a.state,a.closed_at,a.attempt_id,a.no_reply_reason,
                   a.observed_usage,a.charged_dimensions",
        )
        .bind(&tenant)
        .bind(&command)
        .bind(state)
        .bind(report.attempt_id.to_string())
        .bind(reason)
        .bind(usage)
        .fetch_optional(&mut **tx)
        .await?;
        match closed {
            Some(closed) => Ok(Outcome::Applied(closed)),
            None => refused(Refusal::ClockBeforeHistory),
        }
    }
}

pub(crate) mod report;

#[cfg(test)]
pub(super) mod tests;
