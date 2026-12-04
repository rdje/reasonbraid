//! Actual Node claim/preparation/attachment and SQLite; no native startup owner.
use super::*;
use crate::{
    Journal, MailboxClaimProgress, MailboxLiveStage, MailboxWireOperation, MailboxWireRequest,
    NodeState,
};
use axum::{body::to_bytes, extract::Request, Json, Router};
use reasonbraid_core::{
    AgentRoleId, AuthorizationRecordId, MailboxCommandId, NodeId, RequestId, TenantId,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{atomic::AtomicUsize, Arc};
use std::time::Duration;

const TOKEN: &str = "controlled-unused-host-token";
fn resources() -> Value {
    json!({"calls":1,"input_tokens":10,"output_tokens":10,"wall_clock_seconds":60})
}
async fn open(path: &std::path::Path, url: &str, id: NodeId) -> Node {
    let node = Node::open(
        path,
        url,
        id.to_string(),
        vec![1, 2],
        rcgen::KeyPair::generate().unwrap(),
    )
    .await
    .unwrap();
    node.channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 7);
    let now = UtcTimestamp::now();
    node.journal()
        .record_server_time(now, now, now)
        .await
        .unwrap();
    *node.state.write().await = NodeState::Schedulable;
    node
}
async fn root(node: &Node, host: &MailboxHostAttachment) -> crate::MailboxLocalRoot {
    let p = host.original_data().command().as_parts();
    let i = p.input.as_parts();
    node.journal()
        .mailbox_local_root(i.tenant_id, i.recipient_role, &p.root.root_message_id)
        .await
        .unwrap()
        .unwrap()
}
async fn unused(
    node: &Node,
    host: &MailboxHostAttachment,
    reason: MailboxBeforeDispatchReason,
) -> MailboxSavedReport {
    let saved = node.record_mailbox_host_unused(host, reason).await.unwrap();
    assert_eq!(
        saved.report.outcome,
        MailboxOutcome::KnownFailure {
            reason: reason.failure()
        }
    );
    assert_eq!(
        saved.report.usage,
        Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0)
        })
    );
    assert_eq!(
        node.record_mailbox_host_unused(host, reason).await.unwrap(),
        saved
    );
    assert_eq!(node.record_mailbox_host_unknown(host).await.unwrap(), saved);
    let totals = root(node, host).await;
    let zero = reasonbraid_core::MailboxResources {
        calls: 0,
        input_tokens: 0,
        output_tokens: 0,
        wall_clock_seconds: 0,
    };
    assert_eq!(totals.held, zero);
    assert_eq!(totals.charged, zero);
    assert_eq!(totals.slots, 0);
    assert_eq!(totals.admissions, 1);
    assert_eq!(
        node.journal()
            .mailbox_local_hold(host.local_hold().command_id)
            .await
            .unwrap()
            .as_ref(),
        Some(host.local_hold())
    );
    assert_eq!(
        node.inspect_mailbox_original(host.local_hold().command_id)
            .await
            .unwrap()
            .live,
        Some(MailboxLiveStage::HostClosedBeforeDispatch)
    );
    assert_eq!(
        host.local_phase().await,
        MailboxHostLocalPhase::TerminalRecorded
    );
    assert!(matches!(
        host.record_local_start_intent().await,
        Err(MailboxHostError::Closing)
    ));
    assert!(host.host.startup.get().is_none());
    assert!(host.host.calls.lock().await.is_empty());
    saved
}

#[tokio::test]
async fn mailbox_host_unused_preserves_first_actual_choice_and_refuses_possible_dispatch() {
    use std::os::unix::fs::PermissionsExt;
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-host-unused", "actual").unwrap();
    let path = fixture.join("node.db");
    let id = NodeId::new();
    let (tenant, role, sender) = (TenantId::new(), AgentRoleId::new(), AgentRoleId::new());
    let now = UtcTimestamp::now();
    let expiry = now.checked_add_millis(600_000).unwrap();
    let limits = json!({"per_attempt":resources(),"per_root":resources(),"max_reply_depth":1,"max_concurrent":1,
        "issued_at":now.checked_add_millis(-60_000).unwrap(),"expires_at":expiry});
    let policy = fixture.join("policy.json");
    std::fs::write(&policy,serde_json::to_vec(&json!({"version":1,"enabled":true,"disclose_full_input":true,
        "tenant_id":tenant,"recipient_role":role,"allowed_senders":[sender],"allowed_kinds":["question"],
        "runtime_profile":"target/unopened-unused-host/runtime.json","provider_profile":"target/unopened-unused-host/provider.json",
        "max_input_bytes":65536,"max_answer_bytes":65536,"limits":limits})).unwrap()).unwrap();
    std::fs::set_permissions(&policy, std::fs::Permissions::from_mode(0o600)).unwrap();
    let policy_name = policy
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let keys = [
        RequestId::new(),
        RequestId::new(),
        RequestId::new(),
        RequestId::new(),
    ];
    let commands = [
        MailboxCommandId::new(),
        MailboxCommandId::new(),
        MailboxCommandId::new(),
        MailboxCommandId::new(),
    ];
    let frames:BTreeMap<_,_>=keys.into_iter().zip(commands).map(|(key,command)| {
        let message=format!("unused-{command}");
        (key,json!({"channel_version":9,"result":{"kind":"original","request_id":key,"command":{
            "command_id":command,"input":{"tenant_id":tenant,"message_id":message,"sender_role":sender,"recipient_role":role,
                "kind":"question","body":"exact unused original\r\nbody","created_at":now.checked_add_millis(-1_000).unwrap(),"expires_at":expiry},
            "root":{"root_message_id":message,"input_depth":0,"limits":limits},
            "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources(),"issued_at":now,"expires_at":expiry},
            "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}}))
    }).collect();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&path, &url, id).await;
    let reader = Journal::open_readonly(&path).await.unwrap();
    let rpc_reader = reader.clone();
    let requests = Arc::new(AtomicUsize::new(0));
    let observed = requests.clone();
    let app=Router::new().fallback(move |request:Request| {
        let (frames,reader,observed)=(frames.clone(),rpc_reader.clone(),observed.clone());
        async move {
            assert_eq!(request.method(),axum::http::Method::POST);
            assert_eq!(request.uri().path(),"/v1/nodes/mailbox");
            observed.fetch_add(1,Ordering::SeqCst);
            let bytes=to_bytes(request.into_body(),crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let request=MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token,TOKEN);assert_eq!(request.as_parts().lease_epoch,7);
            Json(match request.as_parts().operation {
                MailboxWireOperation::Claim {request_id} => {
                    assert!(reader.mailbox_claim(request_id).await.unwrap().is_some());frames[&request_id].clone()
                },
                MailboxWireOperation::Receipt {command_id} => json!({"channel_version":9,"result":{"kind":"received",
                    "command_id":command_id,"exposed_at":now,"received_at":UtcTimestamp::now(),"replayed":false}}),
                MailboxWireOperation::CheckStart {command_id} => json!({"channel_version":9,"result":{"kind":"start_checked",
                    "command_id":command_id,"tenant_id":tenant,"recipient_role":role,"node_id":id,"lease_epoch":7,"checked_at":UtcTimestamp::now(),
                    "handle_authorization_id":AuthorizationRecordId::new(),"send_authorization_id":AuthorizationRecordId::new()}}),
                _ => panic!("unused reporting must send no report or source request"),
            })
        }
    });
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let exercise = async move {
        let mut hosts = Vec::new();
        for key in keys {
            let MailboxClaimProgress::Original { original, .. } = node
                .claim_mailbox_delivery(key, &policy_name)
                .await
                .unwrap()
            else {
                panic!("original required")
            };
            let prepared = node
                .prepare_mailbox_original(&original, &policy_name)
                .await
                .unwrap();
            hosts.push(
                node.attach_mailbox_host(prepared, &policy_name)
                    .await
                    .unwrap(),
            );
        }
        let writes = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(&path)
                    .foreign_keys(true),
            )
            .await
            .unwrap();
        let before = requests.load(Ordering::SeqCst);
        let foreign = open(&fixture.join("foreign.db"), &url, id).await;
        let host = &hosts[0];
        let hold = host.local_hold().clone();
        let cut = host.monotonic_deadline();
        let reason = MailboxBeforeDispatchReason::RuntimeUnavailable;
        assert!(matches!(
            foreign.record_mailbox_host_unused(host, reason).await,
            Err(MailboxHostError::ForeignOriginal)
        ));
        *node.state.write().await = NodeState::Offline;
        for (name, table) in [
            ("unused_report_fault", "mailbox_outgoing_reports"),
            ("unused_settlement_fault", "mailbox_local_settlements"),
        ] {
            sqlx::query(&format!("CREATE TRIGGER {name} BEFORE INSERT ON {table} BEGIN SELECT RAISE(ABORT,'controlled unused host fault'); END")).execute(&writes).await.unwrap();
            assert!(matches!(node.record_mailbox_host_unused(host,reason).await,
                Err(MailboxHostError::Journal(error)) if matches!(*error,crate::MailboxJournalError::Storage(_))));
            sqlx::query(&format!("DROP TRIGGER {name}"))
                .execute(&writes)
                .await
                .unwrap();
            assert!(node
                .journal()
                .mailbox_report(commands[0])
                .await
                .unwrap()
                .is_none());
            assert_eq!(
                node.journal()
                    .mailbox_attempt(commands[0])
                    .await
                    .unwrap()
                    .unwrap()
                    .status,
                ProviderAttemptState::Prepared
            );
            assert_eq!(root(&node, host).await.held, hold.held);
            assert_eq!(root(&node, host).await.slots, 1);
        }
        let original = host.host.context.original.upgrade().unwrap();
        let first = original
            .preparation
            .lock()
            .await
            .host_terminal
            .as_ref()
            .unwrap()
            .clone();
        assert!(first.is_unused() && !first.recorded);
        assert_eq!(
            node.inspect_mailbox_original(commands[0])
                .await
                .unwrap()
                .live,
            Some(MailboxLiveStage::HostTerminalPending)
        );
        assert!(matches!(
            node.record_mailbox_host_unused(host, MailboxBeforeDispatchReason::InputUnsupported)
                .await,
            Err(MailboxHostError::History)
        ));
        let block = writes.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut pending = Box::pin(node.record_mailbox_host_unused(host, reason));
        assert!(
            tokio::time::timeout(Duration::from_millis(20), &mut pending)
                .await
                .is_err()
        );
        drop(pending);
        block.rollback().await.unwrap();
        let saved = unused(&node, host, reason).await;
        assert!(first.matches_saved(&saved));
        assert_eq!(host.monotonic_deadline(), cut);
        let reopened = open(&path, &url, id).await;
        assert!(matches!(
            reopened.record_mailbox_host_unused(host, reason).await,
            Err(MailboxHostError::ForeignOriginal)
        ));
        assert_eq!(
            reopened
                .inspect_mailbox_original(commands[0])
                .await
                .unwrap()
                .live,
            None
        );
        assert_eq!(root(&reopened, host).await, root(&node, host).await);
        // The canceled actual intent never returns its unconstructible handle.
        *node.state.write().await = NodeState::Schedulable;
        let host = &hosts[1];
        let block = writes.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut pending = Box::pin(host.record_local_start_intent());
        assert!(
            tokio::time::timeout(Duration::from_millis(20), &mut pending)
                .await
                .is_err()
        );
        assert_eq!(
            host.local_phase().await,
            MailboxHostLocalPhase::IntentClaimed
        );
        drop(pending);
        block.rollback().await.unwrap();
        assert_eq!(
            node.journal()
                .mailbox_attempt(commands[1])
                .await
                .unwrap()
                .unwrap()
                .status,
            ProviderAttemptState::Prepared
        );
        *node.state.write().await = NodeState::Offline;
        unused(
            &node,
            host,
            MailboxBeforeDispatchReason::LocalAdmissionRefused,
        )
        .await;
        // Empty registrations cannot authorize unused credit after possible Dispatch.
        *node.state.write().await = NodeState::Schedulable;
        let host = &hosts[2];
        let intent = host.record_local_start_intent().await.unwrap();
        let held = root(&node, host).await;
        assert!(matches!(
            node.record_mailbox_host_unused(host, reason).await,
            Err(MailboxHostError::UnusedUnavailable)
        ));
        let unknown = node.record_mailbox_host_unknown(host).await.unwrap();
        assert!(matches!(
            unknown.report.outcome,
            MailboxOutcome::OutcomeUnknown { .. }
        ));
        assert!(matches!(
            node.record_mailbox_host_unused(host, reason).await,
            Err(MailboxHostError::UnusedUnavailable)
        ));
        assert_eq!(root(&node, host).await, held);
        assert!(matches!(
            intent
                .prepare_local_startup("target/unopened-unused-host/startup.json")
                .await,
            Err(MailboxHostError::Closing)
        ));
        assert!(host.host.startup.get().is_none());
        // Public zero report DATA remains uncredited even with a live host.
        let host = &hosts[3];
        let held = root(&node, host).await;
        let report = MailboxReport {
            command_id: commands[3],
            attempt_id: host.local_hold().attempt_id,
            outcome: MailboxOutcome::KnownFailure {
                reason: reason.failure(),
            },
            usage: Some(MailboxUsage {
                calls: Some(0),
                input_tokens: Some(0),
                output_tokens: Some(0),
                wall_clock_seconds: Some(0),
            }),
        };
        node.journal()
            .record_mailbox_before_dispatch_report(EventId::new(), &report, UtcTimestamp::now())
            .await
            .unwrap();
        assert!(matches!(
            node.record_mailbox_host_unused(host, reason).await,
            Err(MailboxHostError::UnusedUnavailable)
        ));
        assert_eq!(root(&node, host).await, held);
        assert_eq!(
            node.inspect_mailbox_original(commands[3])
                .await
                .unwrap()
                .live,
            Some(MailboxLiveStage::HostAttached)
        );
        assert_eq!(requests.load(Ordering::SeqCst), before);
        writes.close().await;
        drop(reopened);
        drop(foreign);
    };
    let result = tokio::spawn(exercise).await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    result.unwrap();
}
