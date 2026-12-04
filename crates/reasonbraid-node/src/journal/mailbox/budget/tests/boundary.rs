use super::*;

#[tokio::test]
async fn local_budget_boundary_rechecks_after_waits_and_records_only_one_first_intent() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-budget-boundary", "start").unwrap();
    let path = fixture.join("node.db");
    let policy_path = fixture.join("policy.json");
    let name = policy_path
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    let journal = Journal::open(&path).await.unwrap();
    let baseline = journal.counts().await.unwrap();
    sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms','0')")
        .execute(&journal.pool)
        .await
        .unwrap();
    let scope = Scope {
        tenant: TenantId::new(),
        role: AgentRoleId::new(),
        sender: AgentRoleId::new(),
    };
    let mut config = policy(scope.tenant, scope.role, scope.sender);
    config["limits"]["per_attempt"]["wall_clock_seconds"] = json!(30);
    config["limits"]["per_root"]["wall_clock_seconds"] = json!(60);
    write(&policy_path, &config);
    let root = MailboxMessageRef::new("msg_boundary_root").unwrap();
    let mut central_parts = limits(10).into_parts();
    central_parts.per_attempt.wall_clock_seconds = 30;
    central_parts.per_root.wall_clock_seconds = 300;
    let central = MailboxLimits::try_from(central_parts).unwrap();
    let first = command(
        &journal,
        &scope,
        &root,
        &central,
        0,
        10,
        UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
    )
    .await;
    let id = first.as_parts().command_id;
    let hold = journal
        .reserve_mailbox_local_budget(id, name)
        .await
        .unwrap()
        .1;
    let second = command(
        &journal,
        &scope,
        &root,
        &central,
        1,
        10,
        UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
    )
    .await;
    journal
        .reserve_mailbox_local_budget(second.as_parts().command_id, name)
        .await
        .unwrap();
    let before = journal.mailbox_attempt(id).await.unwrap().unwrap();
    let totals = journal
        .mailbox_local_root(scope.tenant, scope.role, &root)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        journal.check_mailbox_budget_startup(&hold, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::WrongAttemptState
        ))
    ));
    let mut changed = hold.clone();
    changed.held.input_tokens = 1;
    assert!(matches!(
        journal.record_mailbox_budget_dispatch(&changed, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::RootConflict
        ))
    ));
    let mut narrowed = config.clone();
    narrowed["limits"]["max_concurrent"] = json!(1);
    write(&policy_path, &narrowed);
    assert!(matches!(
        journal.record_mailbox_budget_dispatch(&hold, name).await,
        Err(MailboxBudgetError::Refused(MailboxBudgetRefusal::Headroom))
    ));
    narrowed = config.clone();
    narrowed["provider_profile"] = json!("target/unopened-budget/changed.json");
    write(&policy_path, &narrowed);
    assert!(matches!(
        journal.record_mailbox_budget_dispatch(&hold, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::PolicyChanged
        ))
    ));
    narrowed = config.clone();
    narrowed["max_answer_bytes"] = json!(32768);
    write(&policy_path, &narrowed);
    assert!(matches!(
        journal.record_mailbox_budget_dispatch(&hold, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::PolicyChanged
        ))
    ));
    write(&policy_path, &config);
    sqlx::query("DELETE FROM channel_state WHERE key='clock_offset_ms'")
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(matches!(
        journal.record_mailbox_budget_dispatch(&hold, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::MissingClock
        ))
    ));
    sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms','0')")
        .execute(&journal.pool)
        .await
        .unwrap();
    let reader = Journal::open_readonly(&path).await.unwrap();
    assert!(matches!(
        reader.record_mailbox_budget_dispatch(&hold, name).await,
        Err(MailboxBudgetError::Journal(MailboxJournalError::Storage(_)))
    ));
    reader.pool.close().await;
    assert_eq!(journal.mailbox_attempt(id).await.unwrap().unwrap(), before);
    // A real later history failure must undo the first status transition.
    sqlx::query("CREATE TRIGGER owned_budget_start_fault BEFORE INSERT ON mailbox_attempt_transitions WHEN NEW.seq=2 BEGIN SELECT RAISE(ABORT,'owned start history fault'); END").execute(&journal.pool).await.unwrap();
    assert!(matches!(
        journal.record_mailbox_budget_dispatch(&hold, name).await,
        Err(MailboxBudgetError::Journal(MailboxJournalError::Storage(_)))
    ));
    assert_eq!(journal.mailbox_attempt(id).await.unwrap().unwrap(), before);
    sqlx::query("DROP TRIGGER owned_budget_start_fault")
        .execute(&journal.pool)
        .await
        .unwrap();
    let other = Journal::open(&path).await.unwrap();
    let (a, b) = tokio::join!(
        journal.record_mailbox_budget_dispatch(&hold, name),
        other.record_mailbox_budget_dispatch(&hold, name)
    );
    assert_ne!(a.is_ok(), b.is_ok());
    let lost = if let Err(error) = a {
        error
    } else {
        b.unwrap_err()
    };
    assert!(matches!(
        lost,
        MailboxBudgetError::Refused(MailboxBudgetRefusal::NotPrepared)
    ));
    other.pool.close().await;
    let started = journal.mailbox_attempt(id).await.unwrap().unwrap();
    assert_eq!(started.status, ProviderAttemptState::Dispatched);
    assert_eq!(started.transitions.len(), 2);
    assert!(matches!(
        journal.record_mailbox_budget_dispatch(&hold, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::NotPrepared
        ))
    ));
    journal
        .check_mailbox_budget_startup(&hold, name)
        .await
        .unwrap();
    assert_eq!(journal.mailbox_attempt(id).await.unwrap().unwrap(), started);
    narrowed = config.clone();
    narrowed["enabled"] = json!(false);
    write(&policy_path, &narrowed);
    assert!(matches!(
        journal.check_mailbox_budget_startup(&hold, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::InputMismatch
        ))
    ));
    fs::remove_file(&policy_path).unwrap();
    assert!(matches!(
        journal.check_mailbox_budget_startup(&hold, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::MissingPolicy
        ))
    ));
    write(&policy_path, &config);
    journal
        .recover_mailbox_attempt(id, UtcTimestamp::now())
        .await
        .unwrap();
    let unknown = journal.mailbox_attempt(id).await.unwrap().unwrap();
    assert!(matches!(
        journal.record_mailbox_budget_dispatch(&hold, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::NotPrepared
        ))
    ));
    assert!(matches!(
        journal.check_mailbox_budget_startup(&hold, name).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::WrongAttemptState
        ))
    ));
    assert_eq!(journal.mailbox_attempt(id).await.unwrap().unwrap(), unknown);
    assert_eq!(
        journal
            .mailbox_local_root(scope.tenant, scope.role, &root)
            .await
            .unwrap()
            .unwrap(),
        totals
    );
    // Policy revocation happens while another connection owns the write lock.
    let revoked_root = MailboxMessageRef::new("msg_revoke_wait").unwrap();
    let revoked_limits = limits(10);
    let revoked = command(
        &journal,
        &scope,
        &revoked_root,
        &revoked_limits,
        0,
        10,
        UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
    )
    .await;
    let revoked_hold = journal
        .reserve_mailbox_local_budget(revoked.as_parts().command_id, name)
        .await
        .unwrap()
        .1;
    let writer = Journal::open(&path).await.unwrap();
    let tx = writer.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let pending = journal.clone();
    let expected = revoked_hold.clone();
    let file = name.to_owned();
    let job = tokio::spawn(async move {
        pending
            .record_mailbox_budget_dispatch(&expected, &file)
            .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    assert!(!job.is_finished());
    narrowed = config.clone();
    narrowed["enabled"] = json!(false);
    write(&policy_path, &narrowed);
    tx.rollback().await.unwrap();
    writer.pool.close().await;
    assert!(matches!(
        job.await.unwrap(),
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::InputMismatch
        ))
    ));
    assert_eq!(
        journal
            .mailbox_attempt(revoked.as_parts().command_id)
            .await
            .unwrap()
            .unwrap()
            .status,
        ProviderAttemptState::Prepared
    );
    write(&policy_path, &config);
    // A newer policy may widen its own window, never the captured original cut.
    let cut_root = MailboxMessageRef::new("msg_cut_wait").unwrap();
    let cut_limits = limits(10);
    let cut_command = command(
        &journal,
        &scope,
        &cut_root,
        &cut_limits,
        0,
        10,
        UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
    )
    .await;
    let mut short = config.clone();
    short["limits"]["expires_at"] = json!(UtcTimestamp::now().checked_add_millis(2_000).unwrap());
    write(&policy_path, &short);
    let cut_hold = journal
        .reserve_mailbox_local_budget(cut_command.as_parts().command_id, name)
        .await
        .unwrap()
        .1;
    assert!(UtcTimestamp::now() < cut_hold.deadline);
    let writer = Journal::open(&path).await.unwrap();
    let tx = writer.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let pending = journal.clone();
    let expected = cut_hold.clone();
    let file = name.to_owned();
    let job = tokio::spawn(async move {
        pending
            .record_mailbox_budget_dispatch(&expected, &file)
            .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    assert!(!job.is_finished());
    write(&policy_path, &config);
    tokio::time::sleep(
        cut_hold
            .deadline
            .checked_duration_since(UtcTimestamp::now())
            .unwrap_or_default()
            + std::time::Duration::from_millis(20),
    )
    .await;
    tx.rollback().await.unwrap();
    writer.pool.close().await;
    assert!(matches!(
        job.await.unwrap(),
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::WindowClosed
        ))
    ));
    assert_eq!(
        journal
            .mailbox_attempt(cut_command.as_parts().command_id)
            .await
            .unwrap()
            .unwrap()
            .status,
        ProviderAttemptState::Prepared
    );
    assert_eq!(
        journal
            .mailbox_local_hold(cut_command.as_parts().command_id)
            .await
            .unwrap()
            .unwrap(),
        cut_hold
    );
    assert_eq!(journal.counts().await.unwrap(), baseline);
    journal.pool.close().await;
    println!("mailbox budget boundary DATA witness: exact original full hold/current source and clock checked after write lock; one competing prepared transition, no replay/unknown success or time refresh; source/answer/slots/clock/readonly/history-fault refusals, startup recheck observes revoked/missing policy, real policy revocation during wait and immutable cut expiry despite widened current window; full holds/thread counts unchanged, no provider/Node/session/host owner or reusable permit");
}
