//! SQLite transaction mechanics only. Native completion authority is exercised
//! separately through the public Node lifecycle; these DATA fixtures mint none.
use super::*;
use crate::journal::mailbox::{budget::settlement as ledger, report};

async fn settle(
    journal: &Journal,
    hold: &MailboxLocalHold,
    event: EventId,
    report: &MailboxReport,
    at: UtcTimestamp,
) -> Result<MailboxRecorded, MailboxJournalError> {
    let mut tx = journal.pool.begin_with("BEGIN IMMEDIATE").await?;
    let result = report::write_completed(&mut tx, event, report, at, hold).await;
    match result {
        Ok(result) => {
            tx.commit().await?;
            Ok(result)
        }
        Err(error) => {
            tx.rollback().await?;
            Err(error)
        }
    }
}

async fn dispatched(
    journal: &Journal,
    scope: &Scope,
    root: &MailboxMessageRef,
    central: &MailboxLimits,
    policy: &str,
) -> MailboxLocalHold {
    let command = command(
        journal,
        scope,
        root,
        central,
        0,
        10,
        UtcTimestamp::now().checked_add_millis(300_000).unwrap(),
    )
    .await;
    let (_, hold) = journal
        .reserve_mailbox_local_budget(command.as_parts().command_id, policy)
        .await
        .unwrap();
    journal
        .record_mailbox_budget_dispatch(&hold, policy)
        .await
        .unwrap();
    hold
}

fn answer(hold: &MailboxLocalHold, usage: Option<MailboxUsage>) -> MailboxReport {
    MailboxReport {
        command_id: hold.command_id,
        attempt_id: hold.attempt_id,
        outcome: MailboxOutcome::Answer {
            body: reasonbraid_core::MailboxBody::new("exact answer\r\n").unwrap(),
        },
        usage,
    }
}

#[tokio::test]
async fn local_settlement_preserves_independent_unknown_zero_and_overhold_dimensions() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-settlement", "dimensions").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let scope = Scope {
        tenant: TenantId::new(),
        role: AgentRoleId::new(),
        sender: AgentRoleId::new(),
    };
    let policy_path = fixture.join("policy.json");
    write(
        &policy_path,
        &policy(scope.tenant, scope.role, scope.sender),
    );
    let relative = policy_path
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms','0')")
        .execute(&journal.pool)
        .await
        .unwrap();
    let central = limits(10);
    let cases = [
        (
            Some(MailboxUsage {
                calls: Some(1),
                input_tokens: Some(2),
                output_tokens: None,
                wall_clock_seconds: None,
            }),
            MailboxResources {
                calls: 0,
                input_tokens: 0,
                output_tokens: 10,
                wall_clock_seconds: 3,
            },
            MailboxResources {
                calls: 1,
                input_tokens: 2,
                output_tokens: 0,
                wall_clock_seconds: 0,
            },
        ),
        (
            Some(MailboxUsage {
                calls: Some(0),
                input_tokens: Some(0),
                output_tokens: Some(0),
                wall_clock_seconds: Some(0),
            }),
            zero(),
            zero(),
        ),
        (
            Some(MailboxUsage {
                calls: Some(3),
                input_tokens: Some(11),
                output_tokens: Some(12),
                wall_clock_seconds: Some(4),
            }),
            zero(),
            MailboxResources {
                calls: 3,
                input_tokens: 11,
                output_tokens: 12,
                wall_clock_seconds: 4,
            },
        ),
        (
            None,
            MailboxResources {
                calls: 1,
                input_tokens: 10,
                output_tokens: 10,
                wall_clock_seconds: 3,
            },
            zero(),
        ),
    ];
    let mut results = Vec::new();
    for (number, (usage, retained, measured)) in cases.into_iter().enumerate() {
        let root = MailboxMessageRef::new(format!("msg_settlement_{number}")).unwrap();
        let hold = dispatched(&journal, &scope, &root, &central, relative).await;
        let event = EventId::new();
        let report = answer(&hold, usage);
        let at = UtcTimestamp::now();
        assert_eq!(
            settle(&journal, &hold, event, &report, at).await.unwrap(),
            MailboxRecorded::New
        );
        let expected = journal
            .mailbox_local_root(scope.tenant, scope.role, &root)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            (
                expected.held,
                expected.charged,
                expected.slots,
                expected.admissions
            ),
            (retained, measured, 0, 1)
        );
        assert_eq!(
            journal
                .mailbox_local_hold(hold.command_id)
                .await
                .unwrap()
                .unwrap(),
            hold
        );
        assert_eq!(
            settle(&journal, &hold, event, &report, at).await.unwrap(),
            MailboxRecorded::Existing
        );
        assert!(settle(&journal, &hold, EventId::new(), &report, at)
            .await
            .is_err());
        let mut changed = report.clone();
        changed.usage = Some(MailboxUsage {
            calls: Some(99),
            input_tokens: None,
            output_tokens: None,
            wall_clock_seconds: None,
        });
        assert!(settle(&journal, &hold, event, &changed, at).await.is_err());
        assert!(settle(
            &journal,
            &hold,
            event,
            &report,
            at.checked_add_millis(1).unwrap()
        )
        .await
        .is_err());
        assert!(sqlx::query(
            "UPDATE mailbox_attempts SET local_settlement_recorded=NULL WHERE command_id=?"
        )
        .bind(hold.command_id.to_string())
        .execute(&journal.pool)
        .await
        .is_err());
        assert!(
            sqlx::query("DELETE FROM mailbox_local_settlements WHERE command_id=?")
                .bind(hold.command_id.to_string())
                .execute(&journal.pool)
                .await
                .is_err()
        );
        assert!(sqlx::query(
            "UPDATE mailbox_local_settlements SET charged=charged WHERE command_id=?"
        )
        .bind(hold.command_id.to_string())
        .execute(&journal.pool)
        .await
        .is_err());
        assert!(sqlx::query("INSERT OR REPLACE INTO mailbox_local_settlements SELECT * FROM mailbox_local_settlements WHERE command_id=?").bind(hold.command_id.to_string()).execute(&journal.pool).await.is_err());
        results.push((root, expected, report, hold));
    }
    journal.pool.close().await;
    let reopened = Journal::open(&path).await.unwrap();
    for (root, expected, report, hold) in results {
        assert_eq!(
            reopened
                .mailbox_local_root(scope.tenant, scope.role, &root)
                .await
                .unwrap()
                .unwrap(),
            expected
        );
        assert_eq!(
            reopened
                .mailbox_report(hold.command_id)
                .await
                .unwrap()
                .unwrap()
                .report,
            report
        );
    }
    reopened.pool.close().await;
}

#[tokio::test]
async fn local_settlement_rolls_back_report_and_marker_and_never_promotes_saved_data() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-settlement", "atomic").unwrap();
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let scope = Scope {
        tenant: TenantId::new(),
        role: AgentRoleId::new(),
        sender: AgentRoleId::new(),
    };
    let policy_path = fixture.join("policy.json");
    write(
        &policy_path,
        &policy(scope.tenant, scope.role, scope.sender),
    );
    let relative = policy_path
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms','0')")
        .execute(&journal.pool)
        .await
        .unwrap();
    let central = limits(10);
    let root = MailboxMessageRef::new("msg_atomic").unwrap();
    let hold = dispatched(&journal, &scope, &root, &central, relative).await;
    let before = journal
        .mailbox_local_root(scope.tenant, scope.role, &root)
        .await
        .unwrap()
        .unwrap();
    let report = answer(
        &hold,
        Some(MailboxUsage {
            calls: Some(1),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: None,
        }),
    );
    let event = EventId::new();
    let at = UtcTimestamp::now();
    sqlx::query("CREATE TRIGGER fail_settlement BEFORE INSERT ON mailbox_local_settlements BEGIN SELECT RAISE(ABORT, 'controlled settlement write failure'); END").execute(&journal.pool).await.unwrap();
    assert!(settle(&journal, &hold, event, &report, at).await.is_err());
    assert!(journal
        .mailbox_report(hold.command_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        journal
            .mailbox_attempt(hold.command_id)
            .await
            .unwrap()
            .unwrap()
            .status,
        ProviderAttemptState::Dispatched
    );
    assert_eq!(
        journal
            .mailbox_local_root(scope.tenant, scope.role, &root)
            .await
            .unwrap()
            .unwrap(),
        before
    );
    sqlx::query("DROP TRIGGER fail_settlement")
        .execute(&journal.pool)
        .await
        .unwrap();
    journal
        .record_mailbox_report(
            event,
            &report,
            crate::MailboxReportDisposition::Ordinary,
            at,
        )
        .await
        .unwrap();
    assert!(settle(&journal, &hold, event, &report, at).await.is_err());
    assert_eq!(
        journal
            .mailbox_local_root(scope.tenant, scope.role, &root)
            .await
            .unwrap()
            .unwrap(),
        before
    );
    let unknown_root = MailboxMessageRef::new("msg_sticky_unknown").unwrap();
    let unknown_hold = dispatched(&journal, &scope, &unknown_root, &central, relative).await;
    let mut unknown = answer(&unknown_hold, report.usage.clone());
    unknown.outcome = MailboxOutcome::OutcomeUnknown {
        reason: MailboxUnknownReason::CompletionUnavailable,
    };
    journal
        .record_mailbox_report(
            EventId::new(),
            &unknown,
            crate::MailboxReportDisposition::Ordinary,
            at,
        )
        .await
        .unwrap();
    assert!(settle(
        &journal,
        &unknown_hold,
        EventId::new(),
        &answer(&unknown_hold, None),
        at
    )
    .await
    .is_err());
    let full = journal
        .mailbox_local_root(scope.tenant, scope.role, &unknown_root)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (full.held, full.charged, full.slots),
        (unknown_hold.held, zero(), 1)
    );
    // Deliberate structural corruption after disabling only the retention
    // trigger proves missing represented settlement is refused, never rebuilt.
    let missing_root = MailboxMessageRef::new("msg_missing_settlement").unwrap();
    let missing = dispatched(&journal, &scope, &missing_root, &central, relative).await;
    settle(
        &journal,
        &missing,
        EventId::new(),
        &answer(&missing, None),
        UtcTimestamp::now(),
    )
    .await
    .unwrap();
    sqlx::query("DROP TRIGGER mailbox_local_settlement_retained")
        .execute(&journal.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM mailbox_local_settlements WHERE command_id=?")
        .bind(missing.command_id.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(journal
        .mailbox_local_root(scope.tenant, scope.role, &missing_root)
        .await
        .is_err());
    let mut tx = journal.pool.begin().await.unwrap();
    assert!(ledger::check_recorded(&mut tx, &missing).await.is_err());
    tx.rollback().await.unwrap();
    journal.pool.close().await;
}

#[tokio::test]
async fn local_settlement_charges_and_unknown_holds_both_constrain_new_admission() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-settlement", "headroom").unwrap();
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let scope = Scope {
        tenant: TenantId::new(),
        role: AgentRoleId::new(),
        sender: AgentRoleId::new(),
    };
    let policy_path = fixture.join("policy.json");
    let mut config = policy(scope.tenant, scope.role, scope.sender);
    config["limits"]["per_root"]["input_tokens"] = json!(10);
    config["limits"]["max_concurrent"] = json!(1);
    write(&policy_path, &config);
    let relative = policy_path
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms','0')")
        .execute(&journal.pool)
        .await
        .unwrap();
    let central = limits(10);
    let root = MailboxMessageRef::new("msg_charged_headroom").unwrap();
    let hold = dispatched(&journal, &scope, &root, &central, relative).await;
    let report = answer(
        &hold,
        Some(MailboxUsage {
            calls: Some(1),
            input_tokens: Some(2),
            output_tokens: None,
            wall_clock_seconds: None,
        }),
    );
    settle(
        &journal,
        &hold,
        EventId::new(),
        &report,
        UtcTimestamp::now(),
    )
    .await
    .unwrap();
    let expires = UtcTimestamp::now().checked_add_millis(300_000).unwrap();
    let too_large = command(&journal, &scope, &root, &central, 1, 10, expires).await;
    assert!(matches!(
        journal
            .reserve_mailbox_local_budget(too_large.as_parts().command_id, relative)
            .await,
        Err(MailboxBudgetError::Refused(MailboxBudgetRefusal::Headroom))
    ));
    // Two eight-token contenders fit individually only after the known slot is
    // released. Serial write admission lets exactly one consume that headroom.
    let first = command(&journal, &scope, &root, &central, 1, 8, expires).await;
    let second = command(&journal, &scope, &root, &central, 1, 8, expires).await;
    let (a, b) = tokio::join!(
        journal.reserve_mailbox_local_budget(first.as_parts().command_id, relative),
        journal.reserve_mailbox_local_budget(second.as_parts().command_id, relative),
    );
    let winner = match (a, b) {
        (
            Ok((MailboxRecorded::New, held)),
            Err(MailboxBudgetError::Refused(MailboxBudgetRefusal::Headroom)),
        )
        | (
            Err(MailboxBudgetError::Refused(MailboxBudgetRefusal::Headroom)),
            Ok((MailboxRecorded::New, held)),
        ) => held,
        other => panic!("exactly one local admission must fit: {other:?}"),
    };
    let totals = journal
        .mailbox_local_root(scope.tenant, scope.role, &root)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            totals.held.input_tokens,
            totals.charged.input_tokens,
            totals.held.output_tokens,
            totals.slots,
            totals.admissions
        ),
        (8, 2, 20, 1, 2)
    );
    journal
        .check_mailbox_budget_preparation(&winner, relative)
        .await
        .unwrap();
    // Current policy must check the charge too; the eight-token hold alone fits.
    config["limits"]["per_attempt"]["input_tokens"] = json!(9);
    config["limits"]["per_root"]["input_tokens"] = json!(9);
    write(&policy_path, &config);
    assert!(matches!(
        journal
            .check_mailbox_budget_preparation(&winner, relative)
            .await,
        Err(MailboxBudgetError::Refused(MailboxBudgetRefusal::Headroom))
    ));
    journal.pool.close().await;
}

#[tokio::test]
async fn local_settlement_unused_requires_fresh_atomic_intent_and_never_promotes_data() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-settlement", "unused").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let scope = Scope {
        tenant: TenantId::new(),
        role: AgentRoleId::new(),
        sender: AgentRoleId::new(),
    };
    let policy_path = fixture.join("policy.json");
    let mut local_policy = policy(scope.tenant, scope.role, scope.sender);
    local_policy["limits"]["per_root"]["input_tokens"] = json!(10);
    local_policy["limits"]["max_concurrent"] = json!(1);
    write(&policy_path, &local_policy);
    let policy_name = policy_path
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms','0')")
        .execute(&journal.pool)
        .await
        .unwrap();
    let central = limits(10);
    for data_only in [true, false] {
        let root = MailboxMessageRef::new(format!("unused-{data_only}")).unwrap();
        let original_command = command(
            &journal,
            &scope,
            &root,
            &central,
            0,
            10,
            UtcTimestamp::now().checked_add_millis(300_000).unwrap(),
        )
        .await;
        let (_, hold) = journal
            .reserve_mailbox_local_budget(original_command.as_parts().command_id, policy_name)
            .await
            .unwrap();
        let next = if data_only {
            None
        } else {
            let candidate = command(
                &journal,
                &scope,
                &root,
                &central,
                1,
                10,
                UtcTimestamp::now().checked_add_millis(300_000).unwrap(),
            )
            .await;
            assert!(journal
                .reserve_mailbox_local_budget(candidate.as_parts().command_id, policy_name)
                .await
                .is_err());
            Some(candidate)
        };
        let mut report = answer(
            &hold,
            Some(MailboxUsage {
                calls: Some(0),
                input_tokens: Some(0),
                output_tokens: Some(0),
                wall_clock_seconds: Some(0),
            }),
        );
        report.outcome = MailboxOutcome::KnownFailure {
            reason: reasonbraid_core::MailboxFailureReason::RuntimeUnavailable,
        };
        let event = EventId::new();
        let at = UtcTimestamp::now();
        if data_only {
            journal
                .record_mailbox_before_dispatch_report(event, &report, at)
                .await
                .unwrap();
        }
        let mut tx = journal.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let result = report::write_unused(&mut tx, event, &report, at, Some(&hold)).await;
        if data_only {
            assert!(matches!(result, Err(MailboxJournalError::Incomplete)));
            assert!(matches!(
                report::write_unused(&mut tx, event, &report, at, None).await,
                Err(MailboxJournalError::Incomplete)
            ));
            tx.rollback().await.unwrap();
            let root = journal
                .mailbox_local_root(scope.tenant, scope.role, &root)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(root.held, hold.held);
            assert_eq!(root.slots, 1);
            continue;
        }
        assert_eq!(result.unwrap(), MailboxRecorded::New);
        tx.commit().await.unwrap();
        let saved = journal
            .mailbox_report(hold.command_id)
            .await
            .unwrap()
            .unwrap();
        let snapshot = journal
            .mailbox_attempt(hold.command_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(snapshot.status, ProviderAttemptState::FailedBeforeDispatch);
        assert_eq!(snapshot.transitions.len(), 2);
        let mut tx = journal.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        assert_eq!(
            report::write_unused(&mut tx, event, &report, at, Some(&hold))
                .await
                .unwrap(),
            MailboxRecorded::Existing
        );
        tx.commit().await.unwrap();
        let root_data = journal
            .mailbox_local_root(scope.tenant, scope.role, &root)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(root_data.held, zero());
        assert_eq!(root_data.charged, zero());
        assert_eq!(root_data.slots, 0);
        assert_eq!(root_data.admissions, 1);
        // Same root capacity becomes usable without rewriting its historic hold.
        let next = next.unwrap();
        journal
            .reserve_mailbox_local_budget(next.as_parts().command_id, policy_name)
            .await
            .unwrap();
        assert_eq!(
            journal
                .mailbox_local_hold(hold.command_id)
                .await
                .unwrap()
                .unwrap(),
            hold
        );
        assert_eq!(
            journal
                .mailbox_report(hold.command_id)
                .await
                .unwrap()
                .unwrap(),
            saved
        );
        report.usage.as_mut().unwrap().input_tokens = None;
        let mut tx = journal.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        assert!(matches!(
            report::write_unused(&mut tx, event, &report, at, Some(&hold)).await,
            Err(MailboxJournalError::InvalidContext)
        ));
        tx.rollback().await.unwrap();
    }
}
