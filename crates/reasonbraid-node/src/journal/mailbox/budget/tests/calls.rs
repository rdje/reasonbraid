use super::*;
use crate::HostBudgetLimits;
use reasonbraid_core::MailboxCallId;

#[tokio::test]
async fn mailbox_calls_bind_original_and_serialize_full_maxima_without_another_root() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-call-budget", "original").unwrap();
    let path = fixture.join("node.db");
    let policy_path = fixture.join("policy.json");
    let base = reasonbraid_core::repository_root().unwrap();
    let name = policy_path.strip_prefix(&base).unwrap().to_str().unwrap();
    let journal = Journal::open(&path).await.unwrap();
    let ordinary = journal.counts().await.unwrap();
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
    let mut central = limits(10).into_parts();
    central.per_attempt.wall_clock_seconds = 30;
    central.per_root.wall_clock_seconds = 300;
    let central = MailboxLimits::try_from(central).unwrap();
    let root = MailboxMessageRef::new("msg_original_call_root").unwrap();
    let data = command(
        &journal,
        &scope,
        &root,
        &central,
        0,
        10,
        Utc::now() + chrono::TimeDelta::minutes(1),
    )
    .await;
    let hold = journal
        .reserve_mailbox_local_budget(data.as_parts().command_id, name)
        .await
        .unwrap()
        .1;
    let before = journal
        .mailbox_local_root(scope.tenant, scope.role, &root)
        .await
        .unwrap()
        .unwrap();
    let maximum = HostBudgetLimits::new(
        reasonbraid_core::BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(2),
            output_tokens: Some(2),
            wall_clock_seconds: Some(1),
        },
        1024,
        1024,
    )
    .unwrap();
    assert!(
        journal
            .reserve_mailbox_host_call(&hold, MailboxCallId::new(), name, maximum)
            .await
            .is_err(),
        "Prepared DATA cannot stand in for the original outer possible-dispatch marker"
    );
    journal
        .record_mailbox_budget_dispatch(&hold, name)
        .await
        .unwrap();
    for (calls, input, wall, request, response) in [
        (0, 2, 1, 1024, 1024),
        (2, 2, 1, 1024, 1024),
        (1, 2, 0, 1024, 1024),
        (1, 11, 1, 1024, 1024),
        (1, 2, 1, 2 * 1024 * 1024 + 1, 1024),
        (1, 2, 1, 1024, 2 * 1024 * 1024 + 1),
    ] {
        let invalid = HostBudgetLimits::new(
            reasonbraid_core::BudgetDimensions {
                calls: Some(calls),
                input_tokens: Some(input),
                output_tokens: Some(2),
                wall_clock_seconds: Some(wall),
            },
            request,
            response,
        )
        .unwrap();
        assert!(matches!(
            journal
                .reserve_mailbox_host_call(&hold, MailboxCallId::new(), name, invalid)
                .await,
            Err(MailboxBudgetError::Refused(MailboxBudgetRefusal::Headroom))
        ));
    }
    let other = Journal::open(&path).await.unwrap();
    let (a, b) = tokio::join!(
        journal.reserve_mailbox_host_call(&hold, MailboxCallId::new(), name, maximum),
        other.reserve_mailbox_host_call(&hold, MailboxCallId::new(), name, maximum)
    );
    assert_ne!(
        a.is_ok(),
        b.is_ok(),
        "one original held call cannot fund two inner calls"
    );
    let call = a.ok().or_else(|| b.ok()).unwrap();
    assert_eq!(call.command_id(), hold.command_id);
    assert_eq!(call.attempt_id(), hold.attempt_id);
    assert_eq!(call.maximum(), maximum);
    assert!(call.call_id().to_string().starts_with("mcl_"));
    let mut changed = hold.clone();
    changed.held.input_tokens += 1;
    assert!(journal
        .record_mailbox_host_call_dispatch(&changed, name, &call)
        .await
        .is_err());
    let mut revoked = config.clone();
    revoked["enabled"] = json!(false);
    write(&policy_path, &revoked);
    assert!(journal
        .record_mailbox_host_call_dispatch(&hold, name, &call)
        .await
        .is_err());
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM mailbox_host_call_dispatches")
        .fetch_one(&journal.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    write(&policy_path, &config);
    let intent = journal
        .record_mailbox_host_call_dispatch(&hold, name, &call)
        .await
        .unwrap();
    let (held_at, dispatched_at): (String, String) = sqlx::query_as(
        "SELECT h.recorded_at,d.recorded_at FROM mailbox_host_call_holds h JOIN mailbox_host_call_dispatches d USING(call_id) WHERE h.call_id=?",
    )
    .bind(call.call_id().to_string())
    .fetch_one(&journal.pool)
    .await
    .unwrap();
    assert!(call.recorded_at() >= hold.admitted_at);
    assert!(intent >= call.recorded_at() && intent < hold.deadline);
    assert_eq!(
        held_at,
        DateTime::<Utc>::from(call.recorded_at()).to_rfc3339()
    );
    assert_eq!(dispatched_at, DateTime::<Utc>::from(intent).to_rfc3339());
    assert!(
        journal
            .record_mailbox_host_call_dispatch(&hold, name, &call)
            .await
            .is_err(),
        "a copied call snapshot cannot record the intent twice"
    );
    assert!(
        journal
            .reserve_mailbox_host_call(&hold, MailboxCallId::new(), name, maximum)
            .await
            .is_err(),
        "dispatch intent is no measured usage or credit"
    );
    let after = journal
        .mailbox_local_root(scope.tenant, scope.role, &root)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after.held, before.held);
    assert_eq!(after.slots, before.slots);
    assert_eq!(after.admissions, before.admissions);
    assert_eq!(journal.counts().await.unwrap(), ordinary);
    let generic: i64 = sqlx::query_scalar("SELECT count(*) FROM host_budget_scopes")
        .fetch_one(&journal.pool)
        .await
        .unwrap();
    assert_eq!(generic, 0);
    other.pool.close().await;
    journal.pool.close().await;
}
