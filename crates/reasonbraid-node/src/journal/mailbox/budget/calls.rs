//! Original-bound per-call ledger DATA, never a live owner or paid-launch permit.
use super::*;
use crate::{HostBudgetLimits, MAX_MAILBOX_SOURCE_REQUEST_BYTES};
use reasonbraid_core::{BudgetDimensions, MailboxCallId};
use sqlx::Row;

// Fixed dedicated mailbox provider/bridge response contract. The generic/task
// profile remains separate. Source integration must bind the actual held profile.
const MAX_RESPONSE_BYTES: u64 = 2 * 1024 * 1024;

/// Immutable historical maximum DATA. Cloning it creates no execution custody,
/// current permission, source receipt, joined completion or refund authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxHostCallHold {
    call_id: MailboxCallId,
    command_id: MailboxCommandId,
    attempt_id: ProviderAttemptId,
    maximum: HostBudgetLimits,
    recorded_at: DateTime<Utc>,
}
impl MailboxHostCallHold {
    /// Pure immutable-root bounds only, without current policy or custody proof.
    pub(crate) fn checked_root(hold: &MailboxLocalHold) -> Result<[u64; 6], MailboxBudgetError> {
        root(hold)
    }
    /// Pure shared value check, not original admission or an execution owner.
    pub(crate) fn checked_maximum(value: HostBudgetLimits) -> Result<[u64; 6], MailboxBudgetError> {
        let requested = amounts(value)?;
        if requested[0] != 1
            || requested[3] == 0
            || requested[4] > MAX_MAILBOX_SOURCE_REQUEST_BYTES as u64
            || requested[5] > MAX_RESPONSE_BYTES
        {
            return Err(refused(MailboxBudgetRefusal::Headroom));
        }
        Ok(requested)
    }
    pub fn call_id(&self) -> MailboxCallId {
        self.call_id
    }
    pub fn command_id(&self) -> MailboxCommandId {
        self.command_id
    }
    pub fn attempt_id(&self) -> ProviderAttemptId {
        self.attempt_id
    }
    pub fn maximum(&self) -> HostBudgetLimits {
        self.maximum
    }
    pub fn recorded_at(&self) -> DateTime<Utc> {
        self.recorded_at
    }
}

fn amounts(value: HostBudgetLimits) -> Result<[u64; 6], MailboxBudgetError> {
    let d = MailboxResources::try_from(value.dimensions()).map_err(|_| incomplete())?;
    Ok([
        d.calls,
        d.input_tokens,
        d.output_tokens,
        d.wall_clock_seconds,
        value.request_bytes(),
        value.response_bytes(),
    ])
}

fn root(hold: &MailboxLocalHold) -> Result<[u64; 6], MailboxBudgetError> {
    let d = hold.held;
    let cap = |bytes| {
        d.calls
            .checked_mul(bytes)
            .filter(|v| *v <= i64::MAX as u64)
            .ok_or_else(|| refused(MailboxBudgetRefusal::Headroom))
    };
    Ok([
        d.calls,
        d.input_tokens,
        d.output_tokens,
        d.wall_clock_seconds,
        cap(MAX_MAILBOX_SOURCE_REQUEST_BYTES as u64)?,
        cap(MAX_RESPONSE_BYTES)?,
    ])
}

fn fits(total: &[u64; 6], limit: &[u64; 6]) -> bool {
    total.iter().zip(limit).all(|(total, limit)| total <= limit)
}

fn read(
    row: &sqlx::sqlite::SqliteRow,
    hold: &MailboxLocalHold,
) -> Result<MailboxHostCallHold, MailboxBudgetError> {
    let id: String = row.try_get("call_id")?;
    let call_id: MailboxCallId = parsed(&id)?;
    let command: String = row.try_get("command_id")?;
    let attempt: String = row.try_get("attempt_id")?;
    if call_id.to_string() != id
        || command != hold.command_id.to_string()
        || attempt != hold.attempt_id.to_string()
        || row.try_get::<i64, _>("exact")? != 1
    {
        return Err(incomplete());
    }
    let number = |name| -> Result<u64, MailboxBudgetError> {
        u64::try_from(row.try_get::<i64, _>(name)?).map_err(|_| incomplete())
    };
    let maximum = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(number("calls")?),
            input_tokens: Some(number("input_tokens")?),
            output_tokens: Some(number("output_tokens")?),
            wall_clock_seconds: Some(number("wall_clock_seconds")?),
        },
        number("request_bytes")?,
        number("response_bytes")?,
    )
    .map_err(|_| incomplete())?;
    let values = amounts(maximum)?;
    let stamp: String = row.try_get("recorded_at")?;
    let recorded_at: DateTime<Utc> = parsed(&stamp)?;
    if values[0] != 1
        || values[3] == 0
        || values[4] > MAX_MAILBOX_SOURCE_REQUEST_BYTES as u64
        || values[5] > MAX_RESPONSE_BYTES
        || recorded_at.to_rfc3339() != stamp
        || UtcTimestamp::from(recorded_at) < hold.admitted_at
        || UtcTimestamp::from(recorded_at) >= hold.deadline
    {
        return Err(incomplete());
    }
    Ok(MailboxHostCallHold {
        call_id,
        command_id: hold.command_id,
        attempt_id: hold.attempt_id,
        maximum,
        recorded_at,
    })
}

/// Scan bounded pages under the caller's transaction; unresolved maxima all
/// remain charged. No copied completion/usage field can reduce this total.
async fn history(
    conn: &mut SqliteConnection,
    hold: &MailboxLocalHold,
    selected: Option<MailboxCallId>,
) -> Result<([u64; 6], Option<MailboxHostCallHold>), MailboxBudgetError> {
    let mut total = [0u64; 6];
    let mut after: Option<String> = None;
    let mut found = None;
    loop {
        let page = sqlx::query("SELECT *, (typeof(calls)='integer' AND typeof(input_tokens)='integer' AND typeof(output_tokens)='integer' AND typeof(wall_clock_seconds)='integer' AND typeof(request_bytes)='integer' AND typeof(response_bytes)='integer') AS exact FROM mailbox_host_call_holds WHERE command_id=? AND (? IS NULL OR call_id>?) ORDER BY call_id LIMIT 16")
            .bind(hold.command_id.to_string()).bind(&after).bind(&after)
            .fetch_all(&mut *conn).await?;
        let done = page.len() < 16;
        for row in page {
            let call = read(&row, hold)?;
            for (total, value) in total.iter_mut().zip(amounts(call.maximum)?) {
                *total = total.checked_add(value).ok_or_else(incomplete)?;
            }
            after = Some(call.call_id.to_string());
            if selected == Some(call.call_id) {
                found = Some(call);
            }
        }
        if done {
            break;
        }
    }
    if !fits(&total, &root(hold)?) {
        return Err(incomplete());
    }
    Ok((total, found))
}

impl Journal {
    /// Reserve immutable per-call DATA inside this existing full mailbox hold.
    /// There is no new root debit or execution owner. Cancellation/unknown commit
    /// may retain an unresolved maximum; it is never refunded or called unused.
    /// The actual future owner chooses its typed call key before awaiting this
    /// operation. This DATA method never mints replacement custody on retry.
    pub async fn reserve_mailbox_host_call(
        &self,
        hold: &MailboxLocalHold,
        call_id: MailboxCallId,
        policy_file: &str,
        maximum: HostBudgetLimits,
    ) -> Result<MailboxHostCallHold, MailboxBudgetError> {
        let requested = MailboxHostCallHold::checked_maximum(maximum)?;
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        boundary::checked(&mut tx, hold, policy_file, ProviderAttemptState::Dispatched).await?;
        let (mut total, _) = history(&mut tx, hold, None).await?;
        for (total, value) in total.iter_mut().zip(requested) {
            *total = total
                .checked_add(value)
                .ok_or_else(|| refused(MailboxBudgetRefusal::Headroom))?;
        }
        if !fits(&total, &root(hold)?) {
            return Err(refused(MailboxBudgetRefusal::Headroom));
        }
        // The history scan can wait. Recheck the original, policy and time after
        // it, before writing intent; this remains an as-of DATA check.
        let (_, now) =
            boundary::checked(&mut tx, hold, policy_file, ProviderAttemptState::Dispatched).await?;
        if UtcTimestamp::from(now) < hold.admitted_at {
            return Err(incomplete());
        }
        let call = MailboxHostCallHold {
            call_id,
            command_id: hold.command_id,
            attempt_id: hold.attempt_id,
            maximum,
            recorded_at: now,
        };
        let mut insert = sqlx::query("INSERT INTO mailbox_host_call_holds(call_id,command_id,attempt_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,recorded_at) VALUES(?,?,?,?,?,?,?,?,?,?)")
            .bind(call.call_id.to_string()).bind(hold.command_id.to_string())
            .bind(hold.attempt_id.to_string());
        for value in requested {
            insert = insert.bind(i64::try_from(value).map_err(|_| incomplete())?);
        }
        insert.bind(now.to_rfc3339()).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(call)
    }

    /// Record possible dispatch once for the exact original held call. Returning
    /// a timestamp proves only this durable DATA write, never a paid-launch
    /// permission, actual source start, joined child or measured usage.
    pub async fn record_mailbox_host_call_dispatch(
        &self,
        hold: &MailboxLocalHold,
        policy_file: &str,
        call: &MailboxHostCallHold,
    ) -> Result<DateTime<Utc>, MailboxBudgetError> {
        if call.command_id != hold.command_id || call.attempt_id != hold.attempt_id {
            return Err(refused(MailboxBudgetRefusal::RootConflict));
        }
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        boundary::checked(&mut tx, hold, policy_file, ProviderAttemptState::Dispatched).await?;
        let (_, stored) = history(&mut tx, hold, Some(call.call_id)).await?;
        if stored.as_ref() != Some(call) {
            return Err(incomplete());
        }
        let (_, now) =
            boundary::checked(&mut tx, hold, policy_file, ProviderAttemptState::Dispatched).await?;
        if now < call.recorded_at {
            return Err(incomplete());
        }
        sqlx::query("INSERT INTO mailbox_host_call_dispatches(call_id,recorded_at) VALUES(?,?)")
            .bind(call.call_id.to_string())
            .bind(now.to_rfc3339())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(now)
    }
}
