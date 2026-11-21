//! Shared connection readers; never reenter the one-connection journal pool.
use super::*;

pub(super) async fn insert_claim(
    conn: &mut SqliteConnection,
    key: RequestId,
    context: &MailboxClaimContext,
    at: DateTime<Utc>,
) -> Result<(), MailboxJournalError> {
    sqlx::query("INSERT INTO mailbox_claims(request_id,tenant_id,recipient_role,node_id,lease_epoch,channel_version,created_at) VALUES(?,?,?,?,?,?,?)")
        .bind(key.to_string()).bind(context.tenant_id.to_string()).bind(context.recipient_role.to_string())
        .bind(&context.node_id).bind(context.lease_epoch).bind(MAILBOX_JOURNAL_CHANNEL_VERSION)
        .bind(at.to_rfc3339()).execute(conn).await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub(super) struct ClaimRow {
    request_id: String,
    tenant_id: String,
    recipient_role: String,
    node_id: String,
    lease_epoch: i64,
    channel_version: i64,
    created_at: String,
    command_id: Option<String>,
}
impl ClaimRow {
    pub(super) fn snapshot(self) -> Result<MailboxClaimSnapshot, MailboxJournalError> {
        let context = MailboxClaimContext {
            tenant_id: parsed(&self.tenant_id)?,
            recipient_role: parsed(&self.recipient_role)?,
            node_id: self.node_id,
            lease_epoch: self.lease_epoch,
        };
        if !context.valid() || self.channel_version != MAILBOX_JOURNAL_CHANNEL_VERSION {
            return Err(MailboxJournalError::Incomplete);
        }
        Ok(MailboxClaimSnapshot {
            request_id: parsed(&self.request_id)?,
            context,
            channel_version: self.channel_version,
            created_at: parsed(&self.created_at)?,
            command_id: self.command_id.as_deref().map(parsed).transpose()?,
        })
    }
}
pub(super) async fn claim(
    conn: &mut SqliteConnection,
    key: RequestId,
) -> Result<Option<ClaimRow>, MailboxJournalError> {
    Ok(sqlx::query_as("SELECT request_id,tenant_id,recipient_role,node_id,lease_epoch,channel_version,created_at,command_id FROM mailbox_claims WHERE request_id=?")
        .bind(key.to_string()).fetch_optional(conn).await?)
}
#[derive(sqlx::FromRow)]
struct CommandRow {
    command_id: String,
    request_id: String,
    tenant_id: String,
    recipient_role: String,
    input_message_id: String,
    root_message_id: String,
    reservation_id: String,
    lease_epoch: i64,
    command_json: String,
    command_sha256: Vec<u8>,
    body_sha256: Vec<u8>,
    recorded_at: String,
}
pub(super) async fn complete_command(
    conn: &mut SqliteConnection,
    command: MailboxCommandId,
) -> Result<Option<MailboxCommandSnapshot>, MailboxJournalError> {
    let row:Option<CommandRow>=sqlx::query_as("SELECT command_id,request_id,tenant_id,recipient_role,input_message_id,root_message_id,reservation_id,lease_epoch,command_json,command_sha256,body_sha256,recorded_at FROM mailbox_commands WHERE command_id=?")
        .bind(command.to_string()).fetch_optional(&mut *conn).await?;
    let Some(row) = row else {
        let bound: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_claims WHERE command_id=?)")
                .bind(command.to_string())
                .fetch_one(conn)
                .await?;
        if bound {
            return Err(MailboxJournalError::Incomplete);
        }
        return Ok(None);
    };
    let data = MailboxCommandData::from_json_slice(row.command_json.as_bytes())
        .map_err(|_| MailboxJournalError::Incomplete)?;
    let canonical = serde_json::to_vec(&data).map_err(|_| MailboxJournalError::Incomplete)?;
    let p = data.as_parts();
    let input = p.input.as_parts();
    let request: RequestId = parsed(&row.request_id)?;
    let claim = claim(conn, request)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?
        .snapshot()?;
    if canonical != row.command_json.as_bytes()
        || Sha256::digest(&canonical).to_vec() != row.command_sha256
        || Sha256::digest(input.body.as_str().as_bytes()).to_vec() != row.body_sha256
        || row.command_id != command.to_string()
        || p.command_id != command
        || row.tenant_id != input.tenant_id.to_string()
        || row.recipient_role != input.recipient_role.to_string()
        || row.input_message_id != input.message_id.as_str()
        || row.root_message_id != p.root.root_message_id.as_str()
        || row.reservation_id != p.reservation.reservation_id.to_string()
        || row.lease_epoch != p.lease_epoch
        || claim.command_id != Some(command)
        || claim.context.tenant_id != input.tenant_id
        || claim.context.recipient_role != input.recipient_role
        || claim.context.lease_epoch != p.lease_epoch
    {
        return Err(MailboxJournalError::Incomplete);
    }
    Ok(Some(MailboxCommandSnapshot {
        claim,
        command: data,
        recorded_at: parsed(&row.recorded_at)?,
    }))
}
#[derive(sqlx::FromRow)]
pub(super) struct ReceiptRow {
    command_id: String,
    exposed_at: String,
    received_at: String,
    recorded_at: String,
}
impl ReceiptRow {
    pub(super) fn snapshot(self) -> Result<MailboxTransportReceipt, MailboxJournalError> {
        Ok(MailboxTransportReceipt {
            command_id: parsed(&self.command_id)?,
            exposed_at: parsed(&self.exposed_at)?,
            received_at: parsed(&self.received_at)?,
            recorded_at: parsed(&self.recorded_at)?,
        })
    }
}
pub(super) async fn receipt(
    conn: &mut SqliteConnection,
    command: MailboxCommandId,
) -> Result<Option<ReceiptRow>, MailboxJournalError> {
    Ok(sqlx::query_as("SELECT command_id,exposed_at,received_at,recorded_at FROM mailbox_transport_receipts WHERE command_id=?")
        .bind(command.to_string()).fetch_optional(conn).await?)
}
