//! One unresolved controller Claim, independent of live producer custody.
use super::*;
use reasonbraid_core::AuthorizationRecordId;
mod terminal_retirement;

#[derive(sqlx::FromRow)]
struct EmptyRow {
    empty_authorization_id: Option<String>,
    empty_decided_at: Option<String>,
    empty_replayed: Option<i64>,
    empty_recorded_at: Option<String>,
}

async fn active(
    conn: &mut SqliteConnection,
) -> Result<Option<MailboxClaimSnapshot>, MailboxJournalError> {
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT request_id FROM mailbox_controller_claims WHERE empty_recorded_at IS NULL LIMIT 2",
    )
    .fetch_all(&mut *conn)
    .await?;
    if keys.len() > 1 {
        return Err(MailboxJournalError::Incomplete);
    }
    let Some(key) = keys.first() else {
        return Ok(None);
    };
    let key: RequestId = parsed(key)?;
    let partial: bool = sqlx::query_scalar("SELECT empty_authorization_id IS NOT NULL OR empty_decided_at IS NOT NULL OR empty_replayed IS NOT NULL FROM mailbox_controller_claims WHERE request_id=?")
        .bind(key.to_string()).fetch_one(&mut *conn).await?;
    if partial {
        return Err(MailboxJournalError::Incomplete);
    }
    let retired: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM mailbox_controller_retirements WHERE request_id=?)",
    )
    .bind(key.to_string())
    .fetch_one(&mut *conn)
    .await?;
    if retired {
        return Err(MailboxJournalError::Incomplete);
    }
    let claim = storage::claim(conn, key)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?
        .snapshot()?;
    if let Some(command) = claim.command_id {
        storage::complete_command(conn, command)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
    }
    Ok(Some(claim))
}

impl Journal {
    /// Durable scheduling DATA only. A stored command never recreates its receive.
    pub async fn mailbox_controller_claim(
        &self,
    ) -> Result<Option<MailboxClaimSnapshot>, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        let claim = active(&mut tx).await?;
        tx.commit().await?;
        Ok(claim)
    }

    /// Atomically retain one Claim before transport. An existing cycle wins even
    /// under a newer context; the caller must reconcile its original identity.
    pub async fn prepare_mailbox_controller_claim(
        &self,
        candidate: RequestId,
        context: &MailboxClaimContext,
        at: DateTime<Utc>,
    ) -> Result<MailboxClaimSnapshot, MailboxJournalError> {
        if !context.valid() {
            return Err(MailboxJournalError::InvalidContext);
        }
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(claim) = active(&mut tx).await? {
            tx.commit().await?;
            return Ok(claim);
        }
        if storage::claim(&mut tx, candidate).await?.is_some() {
            return Err(MailboxJournalError::Conflict);
        }
        storage::insert_claim(&mut tx, candidate, context, at).await?;
        sqlx::query("INSERT INTO mailbox_controller_claims(request_id) VALUES(?)")
            .bind(candidate.to_string())
            .execute(&mut *tx)
            .await?;
        let claim = active(&mut tx)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        tx.commit().await?;
        Ok(claim)
    }

    /// Save a checked Empty decision as DATA, opening the next scheduling cycle.
    /// Caller owns the actual matching channel response; this grants no authority.
    /// A bound original cannot be retired here, including after process reopen.
    pub async fn record_mailbox_controller_empty(
        &self,
        key: RequestId,
        authorization: AuthorizationRecordId,
        decided: DateTime<Utc>,
        replayed: bool,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let claim = storage::claim(&mut tx, key)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?
            .snapshot()?;
        if claim.command_id.is_some() {
            return Err(MailboxJournalError::Conflict);
        }
        let row: Option<EmptyRow> = sqlx::query_as(
            "SELECT empty_authorization_id,empty_decided_at,empty_replayed,empty_recorded_at FROM mailbox_controller_claims WHERE request_id=?")
            .bind(key.to_string()).fetch_optional(&mut *tx).await?;
        let row = row.ok_or(MailboxJournalError::Incomplete)?;
        match (
            row.empty_authorization_id,
            row.empty_decided_at,
            row.empty_replayed,
            row.empty_recorded_at,
        ) {
            (Some(auth), Some(decision), Some(replay), Some(recorded)) => {
                let auth: AuthorizationRecordId = parsed(&auth)?;
                let decision: DateTime<Utc> = parsed(&decision)?;
                let _: DateTime<Utc> = parsed(&recorded)?;
                if !(0..=1).contains(&replay) {
                    return Err(MailboxJournalError::Incomplete);
                }
                if auth != authorization || decision != decided {
                    return Err(MailboxJournalError::Conflict);
                }
                // A replay flag can change, but never replace first receipt DATA.
                return finish(tx, MailboxRecorded::Existing).await;
            }
            (None, None, None, None) => {}
            _ => return Err(MailboxJournalError::Incomplete),
        }
        sqlx::query("UPDATE mailbox_controller_claims SET empty_authorization_id=?,empty_decided_at=?,empty_replayed=?,empty_recorded_at=? WHERE request_id=?")
            .bind(authorization.to_string()).bind(decided.to_rfc3339()).bind(replayed).bind(at.to_rfc3339()).bind(key.to_string()).execute(&mut *tx).await?;
        finish(tx, MailboxRecorded::New).await
    }
}

#[cfg(test)]
mod tests;
