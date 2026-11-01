//! Original local attempt DATA, with a checked canonical history. No producer.
use super::*;
use reasonbraid_core::{
    EventId, ProviderAttemptId, ProviderAttemptState, ProviderAttemptTransition,
};

/// A retained journal transition, not proof of dispatch or provider completion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxAttemptTransition {
    pub sequence: u32,
    pub from: Option<ProviderAttemptState>,
    pub event: Option<ProviderAttemptTransition>,
    pub to: ProviderAttemptState,
    pub at: DateTime<Utc>,
}
/// Historical boundary classification only. Cloning/reading this snapshot does
/// not create original custody, current admission or permission to retry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxAttemptSnapshot {
    pub command_id: MailboxCommandId,
    pub attempt_id: ProviderAttemptId,
    pub status: ProviderAttemptState,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub report_event_id: Option<EventId>,
    pub local_budget_recorded: bool,
    pub transitions: Vec<MailboxAttemptTransition>,
}

#[derive(sqlx::FromRow)]
struct OperationRow {
    attempt_id: String,
    created_at: String,
}
#[derive(sqlx::FromRow)]
struct AttemptRow {
    attempt_id: String,
    command_id: String,
    status: String,
    created_at: String,
    updated_at: String,
    local_budget_recorded: Option<i64>,
}
#[derive(sqlx::FromRow)]
struct TransitionRow {
    seq: i64,
    from_status: Option<String>,
    event: Option<String>,
    to_status: String,
    at: String,
}
fn event(value: &str) -> Result<ProviderAttemptTransition, MailboxJournalError> {
    use ProviderAttemptTransition::*;
    [
        Dispatch,
        FailBeforeDispatch,
        Complete,
        FailKnown,
        MarkOutcomeUnknown,
        Reconcile,
    ]
    .into_iter()
    .find(|event| event.as_str() == value)
    .ok_or(MailboxJournalError::Incomplete)
}

pub(super) async fn read(
    conn: &mut SqliteConnection,
    command: MailboxCommandId,
) -> Result<Option<MailboxAttemptSnapshot>, MailboxJournalError> {
    // Also refuses a marked original whose full command has gone missing.
    let original = storage::complete_command(conn, command).await?;
    let operation: Option<OperationRow> =
        sqlx::query_as("SELECT attempt_id,created_at FROM mailbox_operations WHERE command_id=?")
            .bind(command.to_string())
            .fetch_optional(&mut *conn)
            .await?;
    let Some(operation) = operation else {
        let orphan: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_attempts WHERE command_id=?)")
                .bind(command.to_string())
                .fetch_one(conn)
                .await?;
        return if orphan {
            Err(MailboxJournalError::Incomplete)
        } else {
            Ok(None)
        };
    };
    original.ok_or(MailboxJournalError::Incomplete)?;
    let row: AttemptRow = sqlx::query_as(
        "SELECT attempt_id,command_id,status,created_at,updated_at,local_budget_recorded FROM mailbox_attempts WHERE attempt_id=?",
    )
    .bind(&operation.attempt_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(MailboxJournalError::Incomplete)?;
    if row.command_id != command.to_string() || row.created_at != operation.created_at {
        return Err(MailboxJournalError::Incomplete);
    }
    let mut snapshot = MailboxAttemptSnapshot {
        command_id: command,
        attempt_id: parsed(&row.attempt_id)?,
        status: parsed(&row.status)?,
        created_at: parsed(&row.created_at)?,
        updated_at: parsed(&row.updated_at)?,
        report_event_id: None,
        local_budget_recorded: match row.local_budget_recorded {
            None => false,
            Some(1) => true,
            _ => return Err(MailboxJournalError::Incomplete),
        },
        transitions: Vec::new(),
    };
    if snapshot.attempt_id.to_string() != row.attempt_id {
        return Err(MailboxJournalError::Incomplete);
    }
    // The canonical acyclic machine has at most four rows including creation.
    // An extra row refuses; corrupt storage cannot grow this reader unboundedly.
    let rows: Vec<TransitionRow> = sqlx::query_as(
        "SELECT seq,from_status,event,to_status,at FROM mailbox_attempt_transitions WHERE attempt_id=? ORDER BY seq LIMIT 5",
    )
    .bind(&row.attempt_id)
    .fetch_all(&mut *conn)
    .await?;
    if rows.is_empty() || rows.len() > 4 {
        return Err(MailboxJournalError::Incomplete);
    }
    let mut current = ProviderAttemptState::Prepared;
    for (index, row) in rows.into_iter().enumerate() {
        let transition = MailboxAttemptTransition {
            sequence: u32::try_from(row.seq).map_err(|_| MailboxJournalError::Incomplete)?,
            from: row.from_status.as_deref().map(parsed).transpose()?,
            event: row.event.as_deref().map(event).transpose()?,
            to: parsed(&row.to_status)?,
            at: parsed(&row.at)?,
        };
        if transition.sequence as usize != index + 1 {
            return Err(MailboxJournalError::Incomplete);
        }
        if index == 0 {
            if transition.from.is_some()
                || transition.event.is_some()
                || transition.to != current
                || transition.at != snapshot.created_at
            {
                return Err(MailboxJournalError::Incomplete);
            }
        } else {
            let next = current
                .apply(transition.event.ok_or(MailboxJournalError::Incomplete)?)
                .map_err(|_| MailboxJournalError::Incomplete)?;
            if transition.from != Some(current) || transition.to != next {
                return Err(MailboxJournalError::Incomplete);
            }
            current = next;
        }
        snapshot.transitions.push(transition);
    }
    if snapshot.status != current
        || snapshot.transitions.last().map(|row| row.at) != Some(snapshot.updated_at)
    {
        return Err(MailboxJournalError::Incomplete);
    }
    snapshot.report_event_id = report::bound_event(conn, &snapshot).await?;
    report::load(conn, &snapshot).await?;
    Ok(Some(snapshot))
}

pub(super) async fn write(
    tx: &mut Transaction<'_, Sqlite>,
    original: &MailboxAttemptSnapshot,
    event: ProviderAttemptTransition,
    at: DateTime<Utc>,
) -> Result<(), MailboxJournalError> {
    let next = original
        .status
        .apply(event)
        .map_err(MailboxJournalError::InvalidTransition)?;
    let changed = sqlx::query("UPDATE mailbox_attempts SET status=?,updated_at=? WHERE attempt_id=? AND command_id=? AND status=?")
        .bind(next.as_str()).bind(at.to_rfc3339()).bind(original.attempt_id.to_string())
        .bind(original.command_id.to_string()).bind(original.status.as_str())
        .execute(&mut **tx).await?;
    if changed.rows_affected() != 1 {
        return Err(MailboxJournalError::Conflict);
    }
    sqlx::query("INSERT INTO mailbox_attempt_transitions(attempt_id,seq,from_status,event,to_status,at) VALUES(?,?,?,?,?,?)")
        .bind(original.attempt_id.to_string()).bind(original.transitions.len() as i64 + 1)
        .bind(original.status.as_str()).bind(event.as_str()).bind(next.as_str())
        .bind(at.to_rfc3339()).execute(&mut **tx).await?;
    Ok(())
}

impl Journal {
    /// Bind one original local attempt to a complete command. This writes DATA
    /// only; New is not current admission or a fresh execution owner.
    pub async fn prepare_mailbox_attempt(
        &self,
        command: MailboxCommandId,
        attempt: ProviderAttemptId,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        storage::complete_command(&mut tx, command)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        if let Some(original) = read(&mut tx, command).await? {
            if original.attempt_id != attempt {
                return Err(MailboxJournalError::Conflict);
            }
            return finish(tx, MailboxRecorded::Existing).await;
        }
        let used: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM mailbox_operations WHERE attempt_id=?)",
        )
        .bind(attempt.to_string())
        .fetch_one(&mut *tx)
        .await?;
        if used {
            return Err(MailboxJournalError::Conflict);
        }
        sqlx::query(
            "INSERT INTO mailbox_operations(command_id,attempt_id,created_at) VALUES(?,?,?)",
        )
        .bind(command.to_string())
        .bind(attempt.to_string())
        .bind(at.to_rfc3339())
        .execute(&mut *tx)
        .await?;
        sqlx::query("INSERT INTO mailbox_attempts(attempt_id,command_id,status,created_at,updated_at) VALUES(?,?,'prepared',?,?)")
            .bind(attempt.to_string()).bind(command.to_string()).bind(at.to_rfc3339()).bind(at.to_rfc3339()).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO mailbox_attempt_transitions(attempt_id,seq,from_status,event,to_status,at) VALUES(?,1,NULL,NULL,'prepared',?)")
            .bind(attempt.to_string()).bind(at.to_rfc3339()).execute(&mut *tx).await?;
        finish(tx, MailboxRecorded::New).await
    }

    /// Persist possible dispatch BEFORE any external work. Exact duplicate
    /// boundary records retain the first instant. No provider is invoked here.
    pub async fn record_mailbox_dispatch(
        &self,
        command: MailboxCommandId,
        attempt: ProviderAttemptId,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let original = read(&mut tx, command)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        if original.attempt_id != attempt {
            return Err(MailboxJournalError::Conflict);
        }
        if original.status == ProviderAttemptState::Dispatched {
            return finish(tx, MailboxRecorded::Existing).await;
        }
        write(&mut tx, &original, ProviderAttemptTransition::Dispatch, at).await?;
        finish(tx, MailboxRecorded::New).await
    }

    /// Close only a still-prepared boundary record. A post-boundary claim of
    /// nondispatch needs actual original proof through later host integration.
    /// This DATA change itself releases no local/central hold and ACKs no input.
    pub async fn close_mailbox_before_dispatch(
        &self,
        command: MailboxCommandId,
        attempt: ProviderAttemptId,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let original = read(&mut tx, command)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        if original.attempt_id != attempt {
            return Err(MailboxJournalError::Conflict);
        }
        if original.status == ProviderAttemptState::FailedBeforeDispatch {
            return finish(tx, MailboxRecorded::Existing).await;
        }
        if original.status != ProviderAttemptState::Prepared {
            return Err(MailboxJournalError::Conflict);
        }
        write(
            &mut tx,
            &original,
            ProviderAttemptTransition::FailBeforeDispatch,
            at,
        )
        .await?;
        finish(tx, MailboxRecorded::New).await
    }

    /// Historical DATA including expired commands; no current permission.
    pub async fn mailbox_attempt(
        &self,
        command: MailboxCommandId,
    ) -> Result<Option<MailboxAttemptSnapshot>, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        let snapshot = read(&mut tx, command).await?;
        tx.commit().await?;
        Ok(snapshot)
    }

    /// Restart classification only: prepared stays prepared; possible dispatch
    /// becomes sticky outcome_unknown once. Never invokes or retries a provider,
    /// guesses usage, refunds a hold or reconstructs original producer custody.
    pub async fn recover_mailbox_attempt(
        &self,
        command: MailboxCommandId,
        at: DateTime<Utc>,
    ) -> Result<Option<MailboxAttemptSnapshot>, MailboxJournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let Some(mut original) = read(&mut tx, command).await? else {
            return Ok(None);
        };
        if original.status == ProviderAttemptState::Dispatched {
            write(
                &mut tx,
                &original,
                ProviderAttemptTransition::MarkOutcomeUnknown,
                at,
            )
            .await?;
            original = read(&mut tx, command)
                .await?
                .ok_or(MailboxJournalError::Incomplete)?;
        }
        tx.commit().await?;
        Ok(Some(original))
    }
}
