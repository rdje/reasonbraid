//! Fresh local boundary DATA, separate from actual Node/producer ownership.
use super::*;

pub(super) async fn checked(
    conn: &mut SqliteConnection,
    expected: &MailboxLocalHold,
    policy_file: &str,
    required: ProviderAttemptState,
) -> Result<(MailboxAttemptSnapshot, DateTime<Utc>), MailboxBudgetError> {
    let full = super::super::storage::complete_command(conn, expected.command_id)
        .await?
        .ok_or_else(incomplete)?;
    let attempt = super::super::attempt::read(conn, expected.command_id)
        .await?
        .ok_or_else(incomplete)?;
    let state = storage::read(conn, &Key::of(&full.command), Some(expected.command_id))
        .await?
        .ok_or_else(incomplete)?;
    let original = state.selected.ok_or_else(incomplete)?;
    if original != *expected {
        return Err(refused(MailboxBudgetRefusal::RootConflict));
    }
    if attempt.status != required {
        return Err(refused(if required == ProviderAttemptState::Prepared {
            MailboxBudgetRefusal::NotPrepared
        } else {
            MailboxBudgetRefusal::WrongAttemptState
        }));
    }
    let policy = MailboxPolicy::load_optional(policy_file)?
        .ok_or_else(|| refused(MailboxBudgetRefusal::MissingPolicy))?;
    let p = full.command.as_parts();
    if !policy.matches_input_data(&p.input) {
        return Err(refused(MailboxBudgetRefusal::InputMismatch));
    }
    if policy.runtime_profile() != original.policy.runtime_profile()
        || policy.provider_profile() != original.policy.provider_profile()
        || policy.max_answer_bytes() < original.policy.max_answer_bytes()
    {
        return Err(refused(MailboxBudgetRefusal::PolicyChanged));
    }
    let correction = recorded_correction(conn).await?;
    // No caller-selected/pre-wait instant. This follows every lock/history and
    // protected file read; later actual producer startup must recheck again.
    let now = UtcTimestamp::now();
    window(&full.command, &policy, now, correction)?;
    if now >= original.deadline || state.root.limits.applicable_at(now).is_err() {
        return Err(refused(MailboxBudgetRefusal::WindowClosed));
    }
    let current = policy.limits().as_parts();
    let frozen = state.root.limits.as_parts();
    let burden = state.root.burden()?;
    if !current.per_attempt.covers(&original.held)
        || !current.per_root.covers(&burden)
        || !frozen.per_root.covers(&burden)
        || state.root.slots
            > u64::from(
                current
                    .max_concurrent
                    .get()
                    .min(frozen.max_concurrent.get()),
            )
        || policy
            .limits()
            .next_reply_depth(p.root.input_depth)
            .is_err()
        || state
            .root
            .limits
            .next_reply_depth(p.root.input_depth)
            .is_err()
    {
        return Err(refused(MailboxBudgetRefusal::Headroom));
    }
    Ok((attempt, now.into()))
}

impl Journal {
    /// Fresh Prepared-state budget/policy DATA check without recording possible
    /// dispatch. Actual retained Node/host custody and current authority remain
    /// independent; success is no reusable producer permission.
    pub async fn check_mailbox_budget_preparation(
        &self,
        expected: &MailboxLocalHold,
        policy_file: &str,
    ) -> Result<(), MailboxBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        checked(
            &mut tx,
            expected,
            policy_file,
            ProviderAttemptState::Prepared,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Record the first budget-checked possible-dispatch intent as DATA. Strict
    /// Prepared CAS: repeated dispatched/unknown calls never succeed as Existing.
    /// Caller must separately retain actual original Node/session/producer
    /// custody; Ok is no reusable paid-launch permit. No provider is invoked.
    pub async fn record_mailbox_budget_dispatch(
        &self,
        expected: &MailboxLocalHold,
        policy_file: &str,
    ) -> Result<(), MailboxBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let (attempt, now) = checked(
            &mut tx,
            expected,
            policy_file,
            ProviderAttemptState::Prepared,
        )
        .await?;
        super::super::attempt::write(
            &mut tx,
            &attempt,
            reasonbraid_core::ProviderAttemptTransition::Dispatch,
            now.into(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Fresh local startup check after that marker, before actual producer work.
    /// It writes no new boundary and supplies no original custody or continuing
    /// permission. Actual Node/host must independently enforce current identity,
    /// exact producer/profile/cancellation and the immutable absolute cut.
    pub async fn check_mailbox_budget_startup(
        &self,
        expected: &MailboxLocalHold,
        policy_file: &str,
    ) -> Result<(), MailboxBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        checked(
            &mut tx,
            expected,
            policy_file,
            ProviderAttemptState::Dispatched,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
