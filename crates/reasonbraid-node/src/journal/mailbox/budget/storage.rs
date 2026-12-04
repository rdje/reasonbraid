//! Checked bounded-page history scan on the caller's coherent connection.
use super::*;

#[derive(sqlx::FromRow)]
pub(super) struct RootRow {
    pub first_command_id: String,
    pub original_limits: String,
    pub founding_policy: String,
    pub policy_sha256: Vec<u8>,
    pub clock_offset_ms: i64,
    pub local_cut: String,
    pub created_at: String,
    pub admission_count: i64,
}
#[derive(sqlx::FromRow)]
struct HoldRow {
    command_id: String,
    attempt_id: String,
    held: String,
    policy_json: String,
    policy_sha256: Vec<u8>,
    command_sha256: Vec<u8>,
    clock_offset_ms: i64,
    admitted_at: String,
    deadline: String,
}

pub(super) async fn read(
    conn: &mut SqliteConnection,
    key: &Key,
    selected: Option<MailboxCommandId>,
) -> Result<Option<State>, MailboxBudgetError> {
    let row: Option<RootRow> = sqlx::query_as("SELECT first_command_id,original_limits,founding_policy,policy_sha256,clock_offset_ms,local_cut,created_at,admission_count FROM mailbox_local_roots WHERE tenant_id=? AND recipient_role=? AND root_message_id=?")
        .bind(key.tenant.to_string()).bind(key.role.to_string()).bind(key.root.as_str()).fetch_optional(&mut *conn).await?;
    let (marked, bad): (i64,i64) = sqlx::query_as("SELECT COUNT(*),COALESCE(SUM(CASE WHEN a.local_budget_recorded=1 THEN 0 ELSE 1 END),0) FROM mailbox_attempts a JOIN mailbox_commands c ON c.command_id=a.command_id WHERE c.tenant_id=? AND c.recipient_role=? AND c.root_message_id=? AND a.local_budget_recorded IS NOT NULL")
        .bind(key.tenant.to_string()).bind(key.role.to_string()).bind(key.root.as_str()).fetch_one(&mut *conn).await?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_holds WHERE tenant_id=? AND recipient_role=? AND root_message_id=?")
        .bind(key.tenant.to_string()).bind(key.role.to_string()).bind(key.root.as_str()).fetch_one(&mut *conn).await?;
    let Some(row) = row else {
        return if marked != 0 || count != 0 {
            Err(incomplete())
        } else {
            Ok(None)
        };
    };
    if bad != 0 || row.admission_count <= 0 || row.admission_count != marked || marked != count {
        return Err(incomplete());
    }
    let original: MailboxLimits = decode(row.original_limits.as_bytes())?;
    if serde_json::to_string(&original).map_err(|_| incomplete())? != row.original_limits {
        return Err(incomplete());
    }
    let policy = MailboxPolicy::parse(row.founding_policy.as_bytes()).map_err(|_| incomplete())?;
    if policy.digest().as_slice() != row.policy_sha256
        || policy.tenant_id() != key.tenant
        || policy.recipient_role() != key.role
        || !policy.enabled()
        || !policy.discloses_full_input()
    {
        return Err(incomplete());
    }
    let created: DateTime<Utc> = parsed(&row.created_at)?;
    let cut = UtcTimestamp::from(parsed::<DateTime<Utc>>(&row.local_cut)?);
    let correction = ClockCorrection::from_offset_ms(row.clock_offset_ms)?;
    if policy.limits().applicable_at(created.into()).is_err()
        || original
            .applicable_at(correction.server_time_at(created.into())?)
            .is_err()
        || cut
            != policy
                .limits()
                .as_parts()
                .expires_at
                .min(correction.local_time_at(original.as_parts().expires_at)?)
    {
        return Err(incomplete());
    }
    let mut state = State {
        root: MailboxLocalRoot {
            tenant_id: key.tenant,
            recipient_role: key.role,
            root_message_id: key.root.clone(),
            limits: root_limits(&original, &policy, created.into(), cut)?,
            created_at: created,
            held: zero(),
            charged: zero(),
            slots: 0,
            admissions: u64::try_from(row.admission_count).map_err(|_| incomplete())?,
        },
        original,
        selected: None,
    };
    let first: MailboxCommandId = parsed(&row.first_command_id)?;
    if first.to_string() != row.first_command_id {
        return Err(incomplete());
    }
    let mut founder = false;
    let mut scanned = 0u64;
    let mut after: Option<String> = None;
    loop {
        let page:Vec<HoldRow>=sqlx::query_as("SELECT command_id,attempt_id,held,policy_json,policy_sha256,command_sha256,clock_offset_ms,admitted_at,deadline FROM mailbox_local_holds WHERE tenant_id=? AND recipient_role=? AND root_message_id=? AND (? IS NULL OR command_id>?) ORDER BY command_id LIMIT 16")
            .bind(key.tenant.to_string()).bind(key.role.to_string()).bind(key.root.as_str()).bind(&after).bind(&after).fetch_all(&mut *conn).await?;
        let done = page.len() < 16;
        for held in page {
            let command: MailboxCommandId = parsed(&held.command_id)?;
            if command.to_string() != held.command_id {
                return Err(incomplete());
            }
            let full = super::super::storage::complete_command(conn, command)
                .await?
                .ok_or_else(incomplete)?;
            let attempt = super::super::attempt::read(conn, command)
                .await?
                .ok_or_else(incomplete)?;
            let p = full.command.as_parts();
            let i = p.input.as_parts();
            let local_policy =
                MailboxPolicy::parse(held.policy_json.as_bytes()).map_err(|_| incomplete())?;
            let maximum: MailboxResources = decode(held.held.as_bytes())?;
            let at: DateTime<Utc> = parsed(&held.admitted_at)?;
            let local_deadline: DateTime<Utc> = parsed(&held.deadline)?;
            let adjustment = ClockCorrection::from_offset_ms(held.clock_offset_ms)?;
            let command_bytes = serde_json::to_vec(&full.command).map_err(|_| incomplete())?;
            if !attempt.local_budget_recorded
                || attempt.attempt_id.to_string() != held.attempt_id
                || i.tenant_id != key.tenant
                || i.recipient_role != key.role
                || p.root.root_message_id != key.root
                || p.root.limits != state.original
                || maximum != p.reservation.held
                || local_policy.digest().as_slice() != held.policy_sha256
                || Sha256::digest(&command_bytes).to_vec() != held.command_sha256
                || !local_policy.matches_input_data(&p.input)
                || serde_json::to_string(&maximum).map_err(|_| incomplete())? != held.held
                || !state.root.limits.as_parts().per_attempt.covers(&maximum)
                || !local_policy
                    .limits()
                    .as_parts()
                    .per_attempt
                    .covers(&maximum)
                || state
                    .root
                    .limits
                    .next_reply_depth(p.root.input_depth)
                    .is_err()
                || local_policy
                    .limits()
                    .next_reply_depth(p.root.input_depth)
                    .is_err()
                || at < created
                || window(&full.command, &local_policy, at.into(), adjustment).is_err()
                || deadline(
                    &state.root,
                    &full.command,
                    &local_policy,
                    at.into(),
                    adjustment,
                )? != UtcTimestamp::from(local_deadline)
                || local_deadline <= at
            {
                return Err(incomplete());
            }
            if command == first {
                if at != created
                    || local_policy != policy
                    || held.clock_offset_ms != row.clock_offset_ms
                {
                    return Err(incomplete());
                }
                founder = true;
            }
            let (retained, charged) = match settlement::load(conn, &attempt, maximum).await? {
                Some(accounting) => (accounting.retained, accounting.measured),
                None => {
                    state.root.slots = state.root.slots.checked_add(1).ok_or_else(incomplete)?;
                    (maximum, zero())
                }
            };
            state.root.held = MailboxResources::try_from(
                state.root.held.dimensions().add(&retained.dimensions())?,
            )
            .map_err(|_| incomplete())?;
            state.root.charged = MailboxResources::try_from(
                state.root.charged.dimensions().add(&charged.dimensions())?,
            )
            .map_err(|_| incomplete())?;
            scanned = scanned.checked_add(1).ok_or_else(incomplete)?;
            if selected == Some(command) {
                state.selected = Some(MailboxLocalHold {
                    command_id: command,
                    attempt_id: attempt.attempt_id,
                    held: maximum,
                    policy: local_policy,
                    admitted_at: at,
                    deadline: local_deadline,
                    clock_offset_ms: held.clock_offset_ms,
                });
            }
            after = Some(held.command_id);
        }
        if done {
            break;
        }
    }
    if !founder || scanned != state.root.admissions {
        return Err(incomplete());
    }
    state.root.burden()?;
    Ok(Some(state))
}
