//! Normal poll and actual closed-original custody; controlled acceptance, no VM.
use super::*;
use crate::{MailboxHostError, MailboxJournalError};

#[cfg(test)]
#[tokio::test]
async fn closed_controller_retirement_preserves_unused_choice_and_reconciles_commit_loss() {
    for reserve in [false, true] {
        run_closed_cycle(reserve).await;
    }
}

#[cfg(test)]
async fn run_closed_cycle(reserve: bool) {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-controller", "closed-cycle").unwrap();
    let path = fixture.join("node.db");
    let policy_path = fixture.join("policy.json");
    let root = reasonbraid_core::repository_root().unwrap();
    let policy_name = policy_path.strip_prefix(&root).unwrap().to_str().unwrap();
    let (tenant, role, sender, id, command) = (
        TenantId::new(),
        AgentRoleId::new(),
        AgentRoleId::new(),
        NodeId::new(),
        MailboxCommandId::new(),
    );
    let now = UtcTimestamp::now();
    let policy = json!({"version":1,"enabled":true,"disclose_full_input":true,"tenant_id":tenant,"recipient_role":role,
        "allowed_senders":[sender],"allowed_kinds":["question"],"runtime_profile":"target/unopened-closed-cycle/runtime.json",
        "provider_profile":"target/unopened-closed-cycle/provider.json","max_input_bytes":65536,"max_answer_bytes":65536,
        "limits":{"per_attempt":resources(),"per_root":resources(),"max_reply_depth":1,"max_concurrent":1,
            "issued_at":now.checked_add_millis(-60_000).unwrap(),"expires_at":now.checked_add_millis(1_200_000).unwrap()}});
    std::fs::write(&policy_path, serde_json::to_vec(&policy).unwrap()).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&policy_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = Node::open(
        &path,
        &url,
        id.to_string(),
        vec![1, 2],
        rcgen::KeyPair::generate().unwrap(),
    )
    .await
    .unwrap();
    node.channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 7);
    *node.state.write().await = NodeState::Schedulable;
    node.journal()
        .record_server_time(now, now, now)
        .await
        .unwrap();
    let journal = Journal::open_readonly(&path).await.unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let checks = Arc::new(AtomicUsize::new(0));
    let (count, check_count) = (requests.clone(), checks.clone());
    let app = Router::new().route("/v1/nodes/mailbox", post(move |request: Request| {
        let (journal, count, check_count) = (journal.clone(), count.clone(), check_count.clone());
        async move {
            count.fetch_add(1, Ordering::SeqCst);
            let bytes = to_bytes(request.into_body(), crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let decoded = MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(decoded.as_parts().fencing_token, TOKEN);
            let result = match decoded.as_parts().operation {
                MailboxWireOperation::Claim {request_id} => {
                    assert_eq!(journal.mailbox_controller_claim().await.unwrap().unwrap().request_id, request_id);
                    return Json(frame(request_id, command, tenant, role, sender, now.checked_add_millis(-500).unwrap(), now.checked_add_millis(600_000).unwrap()));
                },
                MailboxWireOperation::Receipt {command_id} => {
                    assert_eq!(command_id, command);
                    assert!(journal.mailbox_command(command).await.unwrap().is_some());
                    json!({"kind":"received","command_id":command,"exposed_at":now.checked_add_millis(-500).unwrap(),"received_at":UtcTimestamp::now(),"replayed":false})
                },
                MailboxWireOperation::CheckStart {command_id} => {
                    assert!(reserve); assert_eq!(command_id, command);
                    check_count.fetch_add(1, Ordering::SeqCst);
                    json!({"kind":"start_checked","command_id":command,"tenant_id":tenant,"recipient_role":role,"node_id":id,"lease_epoch":7,
                        "checked_at":UtcTimestamp::now(),"handle_authorization_id":AuthorizationRecordId::new(),"send_authorization_id":AuthorizationRecordId::new()})
                },
                _ => panic!("no report/provider request in this controlled acceptance test"),
            };
            Json(json!({"channel_version":9,"result":result}))
        }
    }));
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let MailboxClaimProgress::Original { original, .. } =
        node.poll_mailbox_delivery(policy_name).await.unwrap()
    else {
        panic!("normal poll must return its actual original");
    };
    let request = original.request_id();
    let weak = Arc::downgrade(&original.original);
    let hold = if reserve {
        Some(
            node.prepare_mailbox_original(&original, policy_name)
                .await
                .unwrap()
                .local_hold()
                .clone(),
        )
    } else {
        None
    };
    let closed = node
        .close_mailbox_original_before_dispatch(
            &original,
            MailboxBeforeDispatchReason::RuntimeUnavailable,
        )
        .await
        .unwrap();
    drop(original);
    let saved = closed.saved_report().clone();
    assert!(closed
        .original()
        .original
        .preparation
        .lock()
        .await
        .host
        .is_none());
    assert!(node.pending_mailbox_host(command).await.is_none());
    assert!(matches!(
        node.prepare_mailbox_original(closed.original(), policy_name)
            .await,
        Err(MailboxPreparationError::Closing)
    ));
    assert!(matches!(
        node.retire_closed_mailbox_controller(&closed).await,
        Err(MailboxHostError::ReportAcceptanceIncomplete)
    ));
    assert!(!closed
        .original()
        .original
        .retirement_requested
        .load(Ordering::Acquire));
    let foreign = Node::open(
        &path,
        &url,
        id.to_string(),
        vec![1, 2],
        rcgen::KeyPair::generate().unwrap(),
    )
    .await
    .unwrap();
    assert!(matches!(
        foreign.retire_closed_mailbox_controller(&closed).await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert!(foreign.pending_mailbox_original(command).is_none());
    drop(foreign);
    let root_id = closed
        .original()
        .data()
        .command()
        .as_parts()
        .root
        .root_message_id
        .clone();
    let local_root = node
        .journal()
        .mailbox_local_root(tenant, role, &root_id)
        .await
        .unwrap();
    if let Some(root) = &local_root {
        assert!(reserve);
        assert_eq!(root.admissions, 1);
        assert_eq!(root.slots, 0);
        let zero = reasonbraid_core::MailboxResources {
            calls: 0,
            input_tokens: 0,
            output_tokens: 0,
            wall_clock_seconds: 0,
        };
        assert_eq!(root.held, zero);
        assert_eq!(root.charged, zero);
    } else {
        assert!(!reserve);
    }
    // Explicit fixture DATA; actual HTTP acceptance/Native integration is child3.
    node.journal()
        .record_mailbox_report_acceptance(
            &crate::MailboxReportAcceptance {
                event_id: saved.event_id,
                command_id: command,
                channel_version: 9,
                accepted_lease_epoch: 7,
                state: crate::MailboxReportAcceptanceState::ClosedNoReply,
                accepted_at: UtcTimestamp::now(),
            },
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    let acceptance = node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .unwrap();
    *node.state.write().await = NodeState::Offline;
    let writer = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::query("CREATE TRIGGER closed_retirement_fault BEFORE INSERT ON mailbox_controller_retirements BEGIN SELECT RAISE(ABORT,'controlled closed retirement failure'); END").execute(&writer).await.unwrap();
    assert!(
        matches!(node.retire_closed_mailbox_controller(&closed).await, Err(MailboxHostError::Journal(error)) if matches!(*error,MailboxJournalError::Storage(_)))
    );
    sqlx::query("DROP TRIGGER closed_retirement_fault")
        .execute(&writer)
        .await
        .unwrap();
    assert_eq!(
        node.journal()
            .mailbox_controller_claim()
            .await
            .unwrap()
            .unwrap()
            .request_id,
        request
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_controller_retirements")
        .fetch_one(&writer)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut observer = Box::pin(node.retire_closed_mailbox_controller(&closed));
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut observer)
            .await
            .is_err()
    );
    drop(observer);
    block.rollback().await.unwrap();
    assert_eq!(
        node.journal()
            .mailbox_controller_claim()
            .await
            .unwrap()
            .unwrap()
            .request_id,
        request
    );
    let (mut arrived, release) = closed.pause_controller_retirement_after_commit_for_test();
    let mut observer = Box::pin(node.retire_closed_mailbox_controller(&closed));
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            result = &mut arrived => result.unwrap(),
            result = &mut observer => panic!("must pause after actual commit: {result:?}"),
        }
    })
    .await
    .unwrap();
    assert!(node
        .journal()
        .mailbox_controller_claim()
        .await
        .unwrap()
        .is_none());
    assert!(node.pending_mailbox_original(command).is_some());
    drop(observer);
    assert!(release.send(()).is_err());
    assert!(matches!(
        node.poll_mailbox_delivery("target/unopened-closed-cycle/policy.json")
            .await
            .unwrap(),
        MailboxClaimProgress::Deferred
    ));
    assert!(node.pending_mailbox_original(command).is_none());
    assert!(!node
        .mailbox
        .entries
        .lock()
        .unwrap()
        .requests
        .contains_key(&request));
    assert!(
        weak.upgrade().is_some(),
        "actual client alias remains until dropped"
    );
    assert!(closed.original().is_retained_by(&node));
    assert_eq!(
        node.retire_closed_mailbox_controller(&closed)
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    let first: (String, String) = sqlx::query_as(
        "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
    )
    .bind(request.to_string())
    .fetch_one(&writer)
    .await
    .unwrap();
    assert_eq!(first.0, saved.event_id.to_string());
    let legacy_date = first.1.parse::<UtcTimestamp>().unwrap().to_rfc3339();
    assert_eq!(first.1, legacy_date);
    assert!(
        sqlx::query("DELETE FROM mailbox_controller_retirements WHERE request_id=?")
            .bind(request.to_string())
            .execute(&writer)
            .await
            .is_err()
    );
    assert!(sqlx::query(
        "UPDATE mailbox_controller_retirements SET retired_at=retired_at WHERE request_id=?"
    )
    .bind(request.to_string())
    .execute(&writer)
    .await
    .is_err());
    // Missing first marker/restored old row must refuse read-only cached replay.
    let retention:String = sqlx::query_scalar("SELECT sql FROM sqlite_master WHERE type='trigger' AND name='mailbox_controller_retirement_retained'").fetch_one(&writer).await.unwrap();
    let mut fault = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("DROP TRIGGER mailbox_controller_retirement_retained")
        .execute(&mut *fault)
        .await
        .unwrap();
    sqlx::query("DELETE FROM mailbox_controller_retirements WHERE request_id=?")
        .bind(request.to_string())
        .execute(&mut *fault)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_controller_claims(request_id) VALUES(?)")
        .bind(request.to_string())
        .execute(&mut *fault)
        .await
        .unwrap();
    fault.commit().await.unwrap();
    assert!(
        matches!(node.retire_closed_mailbox_controller(&closed).await,Err(MailboxHostError::Journal(error)) if matches!(*error,MailboxJournalError::Incomplete))
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_controller_retirements")
        .fetch_one(&writer)
        .await
        .unwrap();
    assert_eq!(count, 0);
    sqlx::query(
        "INSERT INTO mailbox_controller_retirements(request_id,event_id,retired_at) VALUES(?,?,'invalid-date')",
    )
    .bind(request.to_string())
    .bind(&first.0)
    .execute(&writer)
    .await
    .unwrap();
    assert!(matches!(
        node.journal()
            .has_mailbox_controller_retirement(request, saved.event_id)
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    let mut restore = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("DELETE FROM mailbox_controller_retirements WHERE request_id=?")
        .bind(request.to_string())
        .execute(&mut *restore)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO mailbox_controller_retirements(request_id,event_id,retired_at) VALUES(?,?,?)",
    )
    .bind(request.to_string())
    .bind(&first.0)
    .bind(&legacy_date)
    .execute(&mut *restore)
    .await
    .unwrap();
    sqlx::query("DELETE FROM mailbox_controller_claims WHERE request_id=?")
        .bind(request.to_string())
        .execute(&mut *restore)
        .await
        .unwrap();
    sqlx::query(&retention)
        .execute(&mut *restore)
        .await
        .unwrap();
    restore.commit().await.unwrap();
    let context = node
        .journal()
        .mailbox_claim(request)
        .await
        .unwrap()
        .unwrap()
        .context;
    let next = node
        .journal()
        .prepare_mailbox_controller_claim(RequestId::new(), &context, UtcTimestamp::now())
        .await
        .unwrap();
    assert_ne!(next.request_id, request);
    assert_eq!(
        node.retire_closed_mailbox_controller(&closed)
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(
        node.journal()
            .mailbox_controller_claim()
            .await
            .unwrap()
            .unwrap(),
        next
    );
    let after: (String, String) = sqlx::query_as(
        "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
    )
    .bind(request.to_string())
    .fetch_one(&writer)
    .await
    .unwrap();
    assert_eq!(first, after);
    assert_eq!(
        node.journal()
            .mailbox_report(command)
            .await
            .unwrap()
            .unwrap(),
        saved
    );
    assert_eq!(
        node.journal()
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .unwrap(),
        acceptance
    );
    assert_eq!(
        node.journal().mailbox_local_hold(command).await.unwrap(),
        hold
    );
    assert_eq!(
        node.journal()
            .mailbox_local_root(tenant, role, &root_id)
            .await
            .unwrap(),
        local_root
    );
    let settlements: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
            .bind(command.to_string())
            .fetch_one(&writer)
            .await
            .unwrap();
    assert_eq!(settlements, i64::from(reserve));
    assert_eq!(checks.load(Ordering::SeqCst), usize::from(reserve));
    assert_eq!(requests.load(Ordering::SeqCst), 2 + usize::from(reserve));
    drop(closed);
    assert!(
        weak.upgrade().is_none(),
        "no original/registry reference cycle"
    );
    let reopened = Node::open(
        &path,
        &url,
        id.to_string(),
        vec![1, 2],
        rcgen::KeyPair::generate().unwrap(),
    )
    .await
    .unwrap();
    for runtime in [&node, &reopened] {
        assert!(runtime.pending_mailbox_original(command).is_none());
        assert!(runtime.pending_mailbox_host(command).await.is_none());
        let MailboxClaimProgress::RecoveryRequired(history) = runtime
            .claim_mailbox_delivery(request, "target/unopened-closed-history/policy.json")
            .await
            .unwrap()
        else {
            panic!("bound history cannot create an original");
        };
        assert_eq!(history.request_id, request);
        assert_eq!(history.command_id, Some(command));
    }
    writer.close().await;
    drop(reopened);
    drop(node);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
