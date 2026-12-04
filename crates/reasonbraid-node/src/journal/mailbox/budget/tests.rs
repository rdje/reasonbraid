use super::*;
use reasonbraid_core::{
    EventId, MailboxInputMessage, MailboxMessageKind, MailboxMessageParts, MailboxOutcome,
    MailboxReport, MailboxReservationId, MailboxUnknownReason, MailboxUsage, NodeId,
};
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;

mod calls;
mod settlement;

fn policy(tenant: TenantId, role: AgentRoleId, sender: AgentRoleId) -> serde_json::Value {
    let now = UtcTimestamp::now();
    json!({"version":1,"enabled":true,"disclose_full_input":true,
        "tenant_id":tenant,"recipient_role":role,"allowed_senders":[sender],
        "allowed_kinds":["question","reply"],
        "runtime_profile":"target/unopened-budget/runtime.json","provider_profile":"target/unopened-budget/provider.json",
        "max_input_bytes":65536,"max_answer_bytes":65536,
        "limits":{"per_attempt":{"calls":1,"input_tokens":10,"output_tokens":10,"wall_clock_seconds":3},
            "per_root":{"calls":2,"input_tokens":20,"output_tokens":20,"wall_clock_seconds":6},
            "max_reply_depth":10,"max_concurrent":2,
            "issued_at":now.checked_add_millis(-60_000).unwrap(),"expires_at":now.checked_add_millis(3_600_000).unwrap()}})
}
fn write(path: &std::path::Path, policy: &serde_json::Value) {
    fs::write(path, serde_json::to_vec(policy).unwrap()).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
}
fn limits(input: u64) -> MailboxLimits {
    let now = UtcTimestamp::now();
    serde_json::from_value(json!({"per_attempt":{"calls":1,"input_tokens":input,"output_tokens":10,"wall_clock_seconds":3},
        "per_root":{"calls":10,"input_tokens":if input==u64::MAX {u64::MAX}else{100},"output_tokens":100,"wall_clock_seconds":30},
        "max_reply_depth":10,"max_concurrent":10,"issued_at":now.checked_add_millis(-60_000).unwrap(),"expires_at":now.checked_add_millis(3_600_000).unwrap()})).unwrap()
}
#[derive(Clone, Copy)]
struct Scope {
    tenant: TenantId,
    role: AgentRoleId,
    sender: AgentRoleId,
}

async fn command(
    journal: &Journal,
    scope: &Scope,
    root: &MailboxMessageRef,
    limits: &MailboxLimits,
    depth: u32,
    input_tokens: u64,
    expires: UtcTimestamp,
) -> MailboxCommandData {
    let Scope {
        tenant,
        role,
        sender,
    } = *scope;
    let now = UtcTimestamp::now();
    let input = MailboxInputMessage::try_from(MailboxMessageParts {
        tenant_id: tenant,
        message_id: if depth == 0 {
            root.clone()
        } else {
            MailboxMessageRef::new(format!("msg_{}", uuid::Uuid::now_v7())).unwrap()
        },
        sender_role: sender,
        recipient_role: role,
        kind: if depth == 0 {
            MailboxMessageKind::Question
        } else {
            MailboxMessageKind::Reply
        },
        body: reasonbraid_core::MailboxBody::new("full original input").unwrap(),
        reply_to: if depth == 0 { None } else { Some(root.clone()) },
        created_at: now.checked_add_millis(-1_000).unwrap(),
        expires_at: expires,
    })
    .unwrap();
    let data:MailboxCommandData=serde_json::from_value(json!({
        "command_id":MailboxCommandId::new(),"input":input,
        "root":{"root_message_id":root,"input_depth":depth,"limits":limits},
        "reservation":{"reservation_id":MailboxReservationId::new(),
            "held":{"calls":1,"input_tokens":input_tokens,"output_tokens":10,"wall_clock_seconds":limits.as_parts().per_attempt.wall_clock_seconds},
            "issued_at":now.checked_add_millis(-500).unwrap(),"expires_at":expires},
        "policy_version":1,"authorization_id":reasonbraid_core::AuthorizationRecordId::new(),"lease_epoch":1
    })).unwrap();
    let context = MailboxClaimContext {
        tenant_id: tenant,
        recipient_role: role,
        node_id: NodeId::new().to_string(),
        lease_epoch: 1,
    };
    let request = RequestId::new();
    journal
        .prepare_mailbox_claim(request, &context, now)
        .await
        .unwrap();
    journal
        .record_mailbox_original(request, &data, now)
        .await
        .unwrap();
    journal
        .prepare_mailbox_attempt(data.as_parts().command_id, ProviderAttemptId::new(), now)
        .await
        .unwrap();
    data
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn local_mailbox_window_cut_preserves_precision_and_rejects_range() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-local-budget", "window-cut").unwrap();
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let scope = Scope {
        tenant: TenantId::new(),
        role: AgentRoleId::new(),
        sender: AgentRoleId::new(),
    };
    let root_id = MailboxMessageRef::new("msg_window_cut").unwrap();
    let limits = limits(10);
    let data = command(
        &journal,
        &scope,
        &root_id,
        &limits,
        0,
        10,
        UtcTimestamp::now().checked_add_millis(30_000).unwrap(),
    )
    .await;
    let policy = MailboxPolicy::parse(
        &serde_json::to_vec(&policy(scope.tenant, scope.role, scope.sender)).unwrap(),
    )
    .unwrap();
    let correction = ClockCorrection::from_offset_ms(1_234).unwrap();
    let reservation = &data.as_parts().reservation;
    let issue = correction.local_time_at(reservation.issued_at).unwrap();
    let expiry = correction.local_time_at(reservation.expires_at).unwrap();
    let before_issue = issue
        .checked_sub_duration(std::time::Duration::from_nanos(1))
        .unwrap();
    let before_expiry = expiry
        .checked_sub_duration(std::time::Duration::from_nanos(1))
        .unwrap();
    for outside in [before_issue, expiry] {
        assert!(matches!(
            window(&data, &policy, outside, correction),
            Err(MailboxBudgetError::Refused(
                MailboxBudgetRefusal::WindowClosed
            ))
        ));
    }
    window(&data, &policy, issue, correction).unwrap();
    window(&data, &policy, before_expiry, correction).unwrap();

    let root = MailboxLocalRoot {
        tenant_id: scope.tenant,
        recipient_role: scope.role,
        root_message_id: root_id,
        limits,
        created_at: issue,
        held: zero(),
        charged: zero(),
        slots: 0,
        admissions: 0,
    };
    let admitted = issue
        .checked_add_duration(std::time::Duration::from_nanos(789))
        .unwrap();
    let expected_cut = admitted
        .checked_add_duration(std::time::Duration::from_secs(3))
        .unwrap();
    let cut = deadline(&root, &data, &policy, admitted, correction).unwrap();
    assert_eq!(cut, expected_cut);
    assert_eq!(
        cut.checked_duration_since(admitted),
        Some(std::time::Duration::from_secs(3))
    );
    assert_eq!(
        deadline(&root, &data, &policy, before_expiry, correction).unwrap(),
        expiry
    );

    let max_whole_seconds = (i64::MAX / 1_000) as u64;
    for seconds in [u64::MAX, max_whole_seconds + 1, max_whole_seconds] {
        let mut candidate = data.clone().into_parts();
        let mut limits = candidate.root.limits.into_parts();
        limits.per_attempt.wall_clock_seconds = seconds;
        limits.per_root.wall_clock_seconds = seconds;
        candidate.root.limits = limits.try_into().unwrap();
        candidate.reservation.held.wall_clock_seconds = seconds;
        let candidate = candidate.try_into().unwrap();
        assert!(
            matches!(
                deadline(&root, &candidate, &policy, admitted, correction),
                Err(MailboxBudgetError::Refused(
                    MailboxBudgetRefusal::WindowClosed
                ))
            ),
            "wall seconds {seconds}"
        );
    }
    journal.pool.close().await;
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn local_root_admission_is_serialized_full_held_fresh_and_never_report_credited() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-local-budget", "admission").unwrap();
    let path = fixture.join("node.db");
    let policy_path = fixture.join("policy.json");
    let relative = policy_path
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(journal.health().await.unwrap().user_version, 20);
    let baseline = journal.counts().await.unwrap();
    let tenant = TenantId::new();
    let role = AgentRoleId::new();
    let sender = AgentRoleId::new();
    let scope = Scope {
        tenant,
        role,
        sender,
    };
    let root = MailboxMessageRef::new("msg_local_root").unwrap();
    let central = limits(10);
    let first = command(
        &journal,
        &scope,
        &root,
        &central,
        0,
        10,
        UtcTimestamp::now().checked_add_millis(1_500).unwrap(),
    )
    .await;
    let first_id = first.as_parts().command_id;
    assert!(matches!(
        journal
            .reserve_mailbox_local_budget(first_id, relative)
            .await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::MissingPolicy
        ))
    ));
    let mut config = policy(tenant, role, sender);
    write(&policy_path, &config);
    assert!(matches!(
        journal
            .reserve_mailbox_local_budget(first_id, relative)
            .await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::MissingClock
        ))
    ));
    sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms','0')")
        .execute(&journal.pool)
        .await
        .unwrap();
    sqlx::query("CREATE TRIGGER owned_local_hold_fault BEFORE INSERT ON mailbox_local_holds BEGIN SELECT RAISE(ABORT,'owned local hold fault'); END").execute(&journal.pool).await.unwrap();
    assert!(matches!(
        journal
            .reserve_mailbox_local_budget(first_id, relative)
            .await,
        Err(MailboxBudgetError::Journal(MailboxJournalError::Storage(_)))
    ));
    assert!(journal
        .mailbox_local_hold(first_id)
        .await
        .unwrap()
        .is_none());
    assert!(
        !journal
            .mailbox_attempt(first_id)
            .await
            .unwrap()
            .unwrap()
            .local_budget_recorded
    );
    sqlx::query("DROP TRIGGER owned_local_hold_fault")
        .execute(&journal.pool)
        .await
        .unwrap();
    let (kind, hold) = journal
        .reserve_mailbox_local_budget(first_id, relative)
        .await
        .unwrap();
    assert_eq!(kind, MailboxRecorded::New);
    assert_eq!(hold.held, first.as_parts().reservation.held);
    assert!(hold.deadline <= first.as_parts().reservation.expires_at);
    assert_eq!(
        journal
            .reserve_mailbox_local_budget(first_id, relative)
            .await
            .unwrap(),
        (MailboxRecorded::Existing, hold.clone())
    );
    let root_before = journal
        .mailbox_local_root(tenant, role, &root)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(root_before.admissions, 1);
    assert_eq!(root_before.held, hold.held);
    assert_eq!(root_before.limits.as_parts().per_root.calls, 2);
    let (created, admitted, deadline): (String, String, String) = sqlx::query_as(
        "SELECT r.created_at,h.admitted_at,h.deadline FROM mailbox_local_roots r JOIN mailbox_local_holds h ON h.command_id=r.first_command_id WHERE h.command_id=?",
    )
    .bind(first_id.to_string())
    .fetch_one(&journal.pool)
    .await
    .unwrap();
    assert_eq!(root_before.created_at, hold.admitted_at);
    assert_eq!(created, root_before.created_at.to_rfc3339());
    assert_eq!(admitted, hold.admitted_at.to_rfc3339());
    assert_eq!(deadline, hold.deadline.to_rfc3339());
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
    let third = command(
        &journal,
        &scope,
        &root,
        &central,
        1,
        10,
        UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
    )
    .await;
    let other = Journal::open(&path).await.unwrap();
    let (a, b) = tokio::join!(
        journal.reserve_mailbox_local_budget(second.as_parts().command_id, relative),
        other.reserve_mailbox_local_budget(third.as_parts().command_id, relative)
    );
    assert_ne!(
        a.is_ok(),
        b.is_ok(),
        "only one complete original envelope fits"
    );
    let loser = if a.is_err() {
        second.as_parts().command_id
    } else {
        third.as_parts().command_id
    };
    other.pool.close().await;
    let frozen = journal
        .mailbox_local_root(tenant, role, &root)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(frozen.slots, 2);
    assert_eq!(frozen.held.calls, 2);
    assert_eq!(frozen.held.input_tokens, 20);
    config["limits"]["per_root"]["calls"] = json!(10);
    config["limits"]["per_root"]["input_tokens"] = json!(100);
    config["limits"]["per_root"]["output_tokens"] = json!(100);
    config["limits"]["per_root"]["wall_clock_seconds"] = json!(30);
    config["limits"]["max_concurrent"] = json!(10);
    write(&policy_path, &config);
    assert!(matches!(
        journal.reserve_mailbox_local_budget(loser, relative).await,
        Err(MailboxBudgetError::Refused(MailboxBudgetRefusal::Headroom))
    ));
    assert_eq!(
        journal
            .mailbox_local_root(tenant, role, &root)
            .await
            .unwrap()
            .unwrap(),
        frozen
    );
    // Public report/status DATA and expiry must not credit an original hold.
    let attempt = journal
        .mailbox_attempt(first_id)
        .await
        .unwrap()
        .unwrap()
        .attempt_id;
    journal
        .record_mailbox_dispatch(first_id, attempt, UtcTimestamp::now())
        .await
        .unwrap();
    journal
        .recover_mailbox_attempt(first_id, UtcTimestamp::now())
        .await
        .unwrap();
    journal
        .record_mailbox_report(
            EventId::new(),
            &MailboxReport {
                command_id: first_id,
                attempt_id: attempt,
                outcome: MailboxOutcome::OutcomeUnknown {
                    reason: MailboxUnknownReason::RecoveryAmbiguous,
                },
                usage: Some(MailboxUsage {
                    calls: Some(0),
                    input_tokens: Some(0),
                    output_tokens: Some(0),
                    wall_clock_seconds: Some(0),
                }),
            },
            MailboxReportDisposition::Ordinary,
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    let wait = hold
        .deadline
        .checked_duration_since(UtcTimestamp::now())
        .unwrap_or_default()
        + std::time::Duration::from_millis(20);
    tokio::time::sleep(wait).await;
    assert!(UtcTimestamp::now() >= hold.deadline);
    assert_eq!(
        journal
            .mailbox_local_root(tenant, role, &root)
            .await
            .unwrap()
            .unwrap(),
        frozen
    );
    fs::remove_file(&policy_path).unwrap();
    assert_eq!(
        journal
            .reserve_mailbox_local_budget(first_id, relative)
            .await
            .unwrap(),
        (MailboxRecorded::Existing, hold.clone())
    );
    write(&policy_path, &config);
    // Full u64 resources survive storage; checked addition refuses overflow.
    let large_root = MailboxMessageRef::new("msg_large_root").unwrap();
    let large_limits = limits(u64::MAX);
    config["limits"]["per_attempt"]["input_tokens"] = json!(u64::MAX);
    config["limits"]["per_root"]["input_tokens"] = json!(u64::MAX);
    write(&policy_path, &config);
    let large = command(
        &journal,
        &scope,
        &large_root,
        &large_limits,
        0,
        u64::MAX,
        UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
    )
    .await;
    let large_hold = journal
        .reserve_mailbox_local_budget(large.as_parts().command_id, relative)
        .await
        .unwrap()
        .1;
    assert_eq!(large_hold.held.input_tokens, u64::MAX);
    let over = command(
        &journal,
        &scope,
        &large_root,
        &large_limits,
        1,
        1,
        UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
    )
    .await;
    assert!(matches!(
        journal
            .reserve_mailbox_local_budget(over.as_parts().command_id, relative)
            .await,
        Err(MailboxBudgetError::Arithmetic(_))
    ));
    assert!(
        !journal
            .mailbox_attempt(over.as_parts().command_id)
            .await
            .unwrap()
            .unwrap()
            .local_budget_recorded
    );
    // Actual SQLite write wait crosses a short original dispatch window.
    let waited_root = MailboxMessageRef::new("msg_waited_root").unwrap();
    let waited_limits = limits(10);
    let expires = UtcTimestamp::now().checked_add_millis(2_000).unwrap();
    let waited = command(
        &journal,
        &scope,
        &waited_root,
        &waited_limits,
        0,
        10,
        expires,
    )
    .await;
    assert!(UtcTimestamp::now() < expires);
    let writer = Journal::open(&path).await.unwrap();
    let tx = writer.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let pending = journal.clone();
    let name = relative.to_owned();
    let id = waited.as_parts().command_id;
    let job = tokio::spawn(async move { pending.reserve_mailbox_local_budget(id, &name).await });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(!job.is_finished());
    tokio::time::sleep(
        expires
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
    assert!(journal.mailbox_local_hold(id).await.unwrap().is_none());
    // Original nullable marker remains compatible with old-field-only writes.
    sqlx::query("UPDATE mailbox_attempts SET status=status WHERE attempt_id=?")
        .bind(attempt.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(sqlx::query(
        "UPDATE mailbox_attempts SET local_budget_recorded=NULL WHERE attempt_id=?"
    )
    .bind(attempt.to_string())
    .execute(&journal.pool)
    .await
    .is_err());
    journal.pool.close().await;
    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(
        journal.mailbox_local_hold(first_id).await.unwrap().unwrap(),
        hold
    );
    assert_eq!(
        journal
            .mailbox_local_root(tenant, role, &root)
            .await
            .unwrap()
            .unwrap(),
        frozen
    );
    sqlx::query("DELETE FROM mailbox_local_holds WHERE command_id=?")
        .bind(first_id.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(matches!(
        journal.mailbox_local_root(tenant, role, &root).await,
        Err(MailboxBudgetError::Refused(
            MailboxBudgetRefusal::Incomplete
        ))
    ));
    assert!(journal
        .reserve_mailbox_local_budget(loser, relative)
        .await
        .is_err());
    assert_eq!(journal.counts().await.unwrap(), baseline);
    journal.pool.close().await;
    println!("local mailbox budget witness: SQLite schema20 complete original full envelope/root and frozen local cut; serialized competing headroom, immutable-marker/history fault rollback, full u64 and checked overflow, actual unchanged write wait crosses original expiry, unknown/zero-report/expiry never credits holds or slots, exact historical replay/reopen/missing-history refusal; no producer, host/session permission, measured usage/refund or thread work");
}

mod boundary;
