//! Full-envelope reservation under the caller's write transaction; no producer.
use super::*;

pub(super) async fn reserve(
    tx: &mut Transaction<'_, Sqlite>,
    command: MailboxCommandId,
    policy_file: &str,
) -> Result<(MailboxRecorded, MailboxLocalHold), MailboxBudgetError> {
    let original = super::super::storage::complete_command(tx, command)
        .await?
        .ok_or_else(incomplete)?;
    let attempt = super::super::attempt::read(tx, command)
        .await?
        .ok_or_else(incomplete)?;
    let key = Key::of(&original.command);
    let previous = storage::read(tx, &key, Some(command)).await?;
    if let Some(hold) = previous.as_ref().and_then(|state| state.selected.clone()) {
        return Ok((MailboxRecorded::Existing, hold));
    }
    if attempt.local_budget_recorded {
        return Err(incomplete());
    }
    if attempt.status != ProviderAttemptState::Prepared {
        return Err(refused(MailboxBudgetRefusal::NotPrepared));
    }
    let policy = MailboxPolicy::load_optional(policy_file)?
        .ok_or_else(|| refused(MailboxBudgetRefusal::MissingPolicy))?;
    if !policy.matches_input_data(&original.command.as_parts().input) {
        return Err(refused(MailboxBudgetRefusal::InputMismatch));
    }
    let offset: Option<String> =
        sqlx::query_scalar("SELECT value FROM channel_state WHERE key='clock_offset_ms'")
            .fetch_optional(&mut **tx)
            .await?;
    let offset = offset
        .ok_or_else(|| refused(MailboxBudgetRefusal::MissingClock))?
        .parse::<i64>()
        .map_err(|_| incomplete())?;
    let correction = ClockCorrection::from_offset_ms(offset)?;
    // Sample only after acquiring the write lock and all policy/history reads.
    let now = Utc::now();
    window(&original.command, &policy, now, correction)?;
    let p = original.command.as_parts();
    let new_root = previous.is_none();
    let mut state = if let Some(state) = previous {
        if state.original != p.root.limits {
            return Err(refused(MailboxBudgetRefusal::RootConflict));
        }
        state
    } else {
        let cut = policy
            .limits()
            .as_parts()
            .expires_at
            .min(correction.local_time_at(p.root.limits.as_parts().expires_at)?);
        State {
            root: MailboxLocalRoot {
                tenant_id: key.tenant,
                recipient_role: key.role,
                root_message_id: key.root.clone(),
                limits: root_limits(&p.root.limits, &policy, now, cut)?,
                created_at: now,
                held: zero(),
                slots: 0,
                admissions: 0,
            },
            original: p.root.limits.clone(),
            selected: None,
        }
    };
    let frozen = state.root.limits.as_parts();
    let current = policy.limits().as_parts();
    if now < state.root.created_at || state.root.limits.applicable_at(now).is_err() {
        return Err(refused(MailboxBudgetRefusal::WindowClosed));
    }
    if !frozen.per_attempt.covers(&p.reservation.held)
        || !current.per_attempt.covers(&p.reservation.held)
        || state
            .root
            .limits
            .next_reply_depth(p.root.input_depth)
            .is_err()
        || policy
            .limits()
            .next_reply_depth(p.root.input_depth)
            .is_err()
    {
        return Err(refused(MailboxBudgetRefusal::Headroom));
    }
    let total = MailboxResources::try_from(
        state
            .root
            .held
            .dimensions()
            .add(&p.reservation.held.dimensions())?,
    )
    .map_err(|_| incomplete())?;
    let count = state
        .root
        .admissions
        .checked_add(1)
        .ok_or_else(incomplete)?;
    let count = i64::try_from(count).map_err(|_| incomplete())?;
    if !frozen.per_root.covers(&total)
        || !current.per_root.covers(&total)
        || state.root.slots
            >= u64::from(
                frozen
                    .max_concurrent
                    .get()
                    .min(current.max_concurrent.get()),
            )
    {
        return Err(refused(MailboxBudgetRefusal::Headroom));
    }
    let cut = deadline(&state.root, &original.command, &policy, now, correction)?;
    if cut <= now {
        return Err(refused(MailboxBudgetRefusal::WindowClosed));
    }
    let changed=sqlx::query("UPDATE mailbox_attempts SET local_budget_recorded=1 WHERE attempt_id=? AND status='prepared' AND local_budget_recorded IS NULL")
        .bind(attempt.attempt_id.to_string()).execute(&mut **tx).await?;
    if changed.rows_affected() != 1 {
        return Err(incomplete());
    }
    if new_root {
        let original_limits = serde_json::to_string(&p.root.limits).map_err(|_| incomplete())?;
        sqlx::query("INSERT INTO mailbox_local_roots(tenant_id,recipient_role,root_message_id,first_command_id,original_limits,founding_policy,policy_sha256,clock_offset_ms,local_cut,created_at,admission_count) VALUES(?,?,?,?,?,?,?,?,?,?,1)")
            .bind(key.tenant.to_string()).bind(key.role.to_string()).bind(key.root.as_str()).bind(command.to_string())
            .bind(original_limits).bind(text(policy.encoded())?).bind(policy.digest().to_vec()).bind(offset)
            .bind(state.root.limits.as_parts().expires_at.to_rfc3339()).bind(now.to_rfc3339()).execute(&mut **tx).await?;
    } else {
        let changed=sqlx::query("UPDATE mailbox_local_roots SET admission_count=? WHERE tenant_id=? AND recipient_role=? AND root_message_id=? AND admission_count=?")
            .bind(count).bind(key.tenant.to_string()).bind(key.role.to_string()).bind(key.root.as_str()).bind(count-1).execute(&mut **tx).await?;
        if changed.rows_affected() != 1 {
            return Err(incomplete());
        }
    }
    let held = serde_json::to_string(&p.reservation.held).map_err(|_| incomplete())?;
    let command_bytes = serde_json::to_vec(&original.command).map_err(|_| incomplete())?;
    sqlx::query("INSERT INTO mailbox_local_holds(command_id,attempt_id,tenant_id,recipient_role,root_message_id,held,policy_json,policy_sha256,command_sha256,clock_offset_ms,admitted_at,deadline) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)")
        .bind(command.to_string()).bind(attempt.attempt_id.to_string()).bind(key.tenant.to_string()).bind(key.role.to_string()).bind(key.root.as_str())
        .bind(held).bind(text(policy.encoded())?).bind(policy.digest().to_vec()).bind(Sha256::digest(&command_bytes).to_vec()).bind(offset)
        .bind(now.to_rfc3339()).bind(cut.to_rfc3339()).execute(&mut **tx).await?;
    state = storage::read(tx, &key, Some(command))
        .await?
        .ok_or_else(incomplete)?;
    Ok((MailboxRecorded::New, state.selected.ok_or_else(incomplete)?))
}
