//! Read-only terminal structure. This owned snapshot is DATA, with no close,
//! expose, dispatch or authentication operation. Caller/H remain independent.
use super::{answered, correction, Stored};
use reasonbraid_core::{MailboxCommandId, MailboxReport, TenantId, UtcTimestamp};
use sha2::{Digest, Sha256};
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};

pub(super) struct History {
    pub tenant: String,
    pub command: String,
    pub input: String,
    pub recipient: String,
    pub node: String,
    pub state: String,
    pub attempt_id: Option<String>,
    pub closed_at: Option<UtcTimestamp>,
    pub valid: bool,
}

impl sqlx::FromRow<'_, PgRow> for History {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            tenant: row.try_get("tenant")?,
            command: row.try_get("command")?,
            input: row.try_get("input")?,
            recipient: row.try_get("recipient")?,
            node: row.try_get("node")?,
            state: row.try_get("state")?,
            attempt_id: row.try_get("attempt_id")?,
            closed_at: row
                .try_get::<Option<time::OffsetDateTime>, _>("closed_at")?
                .map(|at| crate::db::decode_utc_timestamp(at, "closed_at"))
                .transpose()?,
            valid: row.try_get("valid")?,
        })
    }
}
impl History {
    pub(super) fn from_locked(locked: &super::super::Locked<'_, '_>) -> Self {
        Self {
            tenant: locked.tenant.clone(),
            command: locked.command.clone(),
            input: locked.route.input_message_id.clone(),
            recipient: locked.route.recipient_role.clone(),
            node: locked.node.clone(),
            state: locked.current.state.clone(),
            attempt_id: locked.current.attempt_id.clone(),
            closed_at: locked.current.closed_at,
            valid: locked.current.valid,
        }
    }
}

/// One structural predicate for existing report replay and non-owning reads.
pub(super) fn original_valid(history: &History, stored: &Stored) -> bool {
    let decoded = MailboxReport::from_json_slice(stored.report_json.as_bytes()).ok();
    let stored_canonical = decoded
        .as_ref()
        .and_then(|value| serde_json::to_string(value).ok());
    if !history.valid
        || stored_canonical.as_deref() != Some(stored.report_json.as_str())
        || Sha256::digest(stored.report_json.as_bytes()).to_vec() != stored.report_fingerprint
        || stored.command_id != history.command
        || stored.input_message_id != history.input
        || stored.recipient_role != history.recipient
        || stored.node_id != history.node
        || stored.completion_status != history.state
        || !matches!(
            stored.completion_status.as_str(),
            "answered" | "closed_no_reply" | "outcome_unknown"
        )
        || history.attempt_id.as_deref() != Some(stored.attempt_id.as_str())
        || !history.closed_at.is_some_and(|at| stored.accepted_at >= at)
        || (stored.completion_status != "answered"
            && (stored.reply_message_id.is_some() || stored.reply_recipient_role.is_some()))
    {
        return false;
    }
    true
}

/// Share accounting first and sample its fields separately after that wait,
/// then retain report/answer/reply/audit/effect rows in existing compatible order.
/// Caller must revalidate its actual context/H after ALL these possible waits.
pub(in crate::mailbox) async fn is_complete_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant: TenantId,
    node: &str,
    command: MailboxCommandId,
) -> Result<bool, sqlx::Error> {
    let tenant = tenant.to_string();
    let command = command.to_string();
    let locked: Option<String> = sqlx::query_scalar(
        "SELECT command_id FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2 FOR SHARE",
    ).bind(&tenant).bind(&command).fetch_optional(&mut **tx).await?;
    if locked.is_none() {
        return Ok(false);
    }
    let history: Option<History> = sqlx::query_as(
        "SELECT c.tenant_id AS tenant,c.command_id AS command,c.input_message_id AS input,
                c.recipient_role AS recipient,c.node_id AS node,a.state,a.attempt_id,a.closed_at,
                COALESCE(mailbox_accounting_row_valid(a,c),FALSE) AS valid
         FROM mailbox_commands c JOIN mailbox_command_accounting a ON (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id)
         WHERE c.tenant_id=$1 AND c.command_id=$2 AND c.node_id=$3",
    ).bind(&tenant).bind(&command).bind(node).fetch_optional(&mut **tx).await?;
    let Some(history) = history else {
        return Ok(false);
    };
    let Some(stored) = super::load_in_tx(tx, &tenant, &command).await? else {
        return Ok(false);
    };
    if !original_valid(&history, &stored) {
        return Ok(false);
    }
    match history.state.as_str() {
        "answered" => answered::history_complete_in_tx(tx, &history, &stored).await,
        "closed_no_reply" | "outcome_unknown" => {
            correction::history_for_report_in_tx(tx, &history, &stored).await
        }
        _ => Ok(false),
    }
}
