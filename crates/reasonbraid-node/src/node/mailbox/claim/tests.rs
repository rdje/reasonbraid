use super::*;
use crate::{Journal, MailboxWireMetadataResult, MailboxWireRequest, NodeState};
use axum::{body::to_bytes, extract::Request, routing::post, Json, Router};
use reasonbraid_core::{AgentRoleId, AuthorizationRecordId, MailboxCommandId, NodeId, TenantId};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::time::Duration;

const TOKEN: &str = "controlled-private-claim-token";
const BODY: &str = "claim full exact\r\nbody";
const T0: &str = "2000-01-01T00:00:00Z";
const T1: &str = "2000-01-01T00:00:01Z";
mod controller;
#[cfg(unix)]
mod poll_custody;
#[cfg(unix)]
mod worker_poll_flow;
#[cfg(unix)]
mod worker_tick;
fn resources() -> Value {
    json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1})
}
fn frame(
    key: RequestId,
    command: MailboxCommandId,
    tenant: TenantId,
    role: AgentRoleId,
    sender: AgentRoleId,
    auth: AuthorizationRecordId,
) -> Value {
    let input = format!("input-{command}");
    json!({"channel_version":9,"result":{"kind":"original","request_id":key,"command":{
        "command_id":command,"input":{"tenant_id":tenant,"message_id":input,"sender_role":sender,"recipient_role":role,
            "kind":"question","body":BODY,"created_at":T0,"expires_at":T1},
        "root":{"root_message_id":input,"input_depth":0,"limits":{"per_attempt":resources(),"per_root":resources(),
            "max_reply_depth":1,"max_concurrent":1,"issued_at":T0,"expires_at":T1}},
        "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources(),"issued_at":T0,"expires_at":T1},
        "policy_version":1,"authorization_id":auth,"lease_epoch":7}}})
}
fn policy(tenant: TenantId, role: AgentRoleId, sender: AgentRoleId) -> Value {
    json!({"version":1,"enabled":true,"disclose_full_input":true,"tenant_id":tenant,"recipient_role":role,
        "allowed_senders":[sender],"allowed_kinds":["question"],"runtime_profile":"target/unopened-claim/runtime.json",
        "provider_profile":"target/unopened-claim/provider.json","max_input_bytes":65536,"max_answer_bytes":65536,
        "limits":{"per_attempt":resources(),"per_root":resources(),"max_reply_depth":1,"max_concurrent":1,
            "issued_at":UtcTimestamp::now().checked_add_millis(-60_000).unwrap(),"expires_at":UtcTimestamp::now().checked_add_millis(600_000).unwrap()}})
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
    *node.state.write().await = NodeState::Schedulable; // Controlled state, no signed issuer qualification.
    node
}

// The per-file route census needs this local compiler-enforced test boundary.
#[cfg(test)]
#[tokio::test]
async fn actual_claim_commits_intent_and_retains_handoff_without_recreating_lost_or_reopened_original(
) {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-claim", "actual-handoff").unwrap();
    let path = fixture.join("node.db");
    let policy_path = fixture.join("policy.json");
    let policy_name = policy_path
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let (tenant, role, sender, id) = (
        TenantId::new(),
        AgentRoleId::new(),
        AgentRoleId::new(),
        NodeId::new(),
    );
    let (key1, key2, command1, command2, auth1, auth2) = (
        RequestId::new(),
        RequestId::new(),
        MailboxCommandId::new(),
        MailboxCommandId::new(),
        AuthorizationRecordId::new(),
        AuthorizationRecordId::new(),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&path, &url, id).await;
    let reader = Journal::open_readonly(&path).await.unwrap();
    let claims = Arc::new(AtomicUsize::new(0));
    let receipts = Arc::new(AtomicUsize::new(0));
    let seen = Arc::new(Mutex::new(BTreeSet::new()));
    let pause = Arc::new(Mutex::new(Some(key1)));
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (count, received, once, wait, signal, resume, controller) = (
        claims.clone(),
        receipts.clone(),
        seen.clone(),
        pause.clone(),
        started.clone(),
        release.clone(),
        reader.clone(),
    );
    let router=Router::new().route("/v1/nodes/mailbox",post(move |request:Request| {
        let (count,received,once,wait,signal,resume,controller)=(count.clone(),received.clone(),once.clone(),wait.clone(),signal.clone(),resume.clone(),controller.clone());
        async move {
            let bytes=to_bytes(request.into_body(),crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();let request=MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token,TOKEN);assert_eq!(request.as_parts().lease_epoch,7);
            let value=match &request.as_parts().operation {
                MailboxWireOperation::Claim {request_id}=>{
                    count.fetch_add(1,Ordering::SeqCst);
                    let intent=controller.mailbox_claim(*request_id).await.unwrap().unwrap();
                    assert_eq!(intent.context.node_id,request.as_parts().node_id);assert_eq!(intent.context.lease_epoch,7);
                    assert!(intent.command_id.is_none(),"exact context intent committed BEFORE Claim");
                    let first=once.lock().unwrap().insert(*request_id);
                    let (command,auth)=if *request_id==key1 {(command1,auth1)} else {assert_eq!(*request_id,key2);(command2,auth2)};
                    if first {
                        let stop={let mut wait=wait.lock().unwrap();if *wait==Some(*request_id) {wait.take();true} else {false}};
                        if stop {signal.notify_one();resume.notified().await;}
                        frame(*request_id,command,tenant,role,sender,auth)
                    } else {json!({"channel_version":9,"result":{"kind":"claim_known","request_id":request_id,"command_id":command,"authorization_id":auth,"decided_at":T0}})}
                }
                MailboxWireOperation::Receipt {command_id}=>{
                    assert!(controller.mailbox_command(*command_id).await.unwrap().is_some(),"full body committed before Receipt");
                    received.fetch_add(1,Ordering::SeqCst);
                    json!({"channel_version":9,"result":{"kind":"received","command_id":command_id,"exposed_at":T0,"received_at":T1,"replayed":false}})
                }
                _=>panic!("unexpected operation"),
            };Json(value)
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let exercise = tokio::spawn(async move {
        let none = RequestId::new();
        assert!(matches!(
            node.claim_mailbox_delivery(none, &policy_name)
                .await
                .unwrap(),
            MailboxClaimProgress::Disabled
        ));
        assert_eq!(claims.load(Ordering::SeqCst), 0);
        assert!(reader.mailbox_claim(none).await.unwrap().is_none());
        let mut data = policy(tenant, role, sender);
        data["enabled"] = json!(false);
        std::fs::write(&policy_path, serde_json::to_vec(&data).unwrap()).unwrap();
        assert!(matches!(
            node.claim_mailbox_delivery(none, &policy_name)
                .await
                .unwrap(),
            MailboxClaimProgress::Disabled
        ));
        std::fs::write(&policy_path, b"{}").unwrap();
        let error = node
            .claim_mailbox_delivery(none, &policy_name)
            .await
            .unwrap_err();
        assert!(matches!(error, MailboxClaimError::Policy(_)));
        assert!(!format!("{error:?} {error}").contains(TOKEN));
        assert_eq!(claims.load(Ordering::SeqCst), 0);
        std::fs::write(
            &policy_path,
            serde_json::to_vec(&policy(tenant, role, sender)).unwrap(),
        )
        .unwrap();
        let faults = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
        let claimant = node.clone();
        let name = policy_name.clone();
        let task = tokio::spawn(async move { claimant.claim_mailbox_delivery(key1, &name).await });
        tokio::time::timeout(Duration::from_secs(5), started.notified())
            .await
            .unwrap();
        let lock = faults.begin_with("BEGIN IMMEDIATE").await.unwrap();
        release.notify_one();
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                if node.pending_mailbox_original(command1).is_some() {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(
            node.pending_mailbox_original(command1).is_some(),
            "handoff registered before blocked body write"
        );
        assert!(reader.mailbox_command(command1).await.unwrap().is_none());
        assert_eq!(receipts.load(Ordering::SeqCst), 0);
        lock.rollback().await.unwrap();
        std::fs::remove_file(&policy_path).unwrap(); // Existing custody bookkeeping needs no new body opt-in.
        let MailboxClaimProgress::Original { original, delivery } = node
            .claim_mailbox_delivery(key1, &policy_name)
            .await
            .unwrap()
        else {
            panic!("live original not resumed")
        };
        assert_eq!(original.command_id(), command1);
        assert!(matches!(delivery, MailboxDeliveryProgress::Recorded(_)));
        assert_eq!(claims.load(Ordering::SeqCst), 1);
        assert_eq!(receipts.load(Ordering::SeqCst), 1);
        assert_eq!(
            reader
                .mailbox_command(command1)
                .await
                .unwrap()
                .unwrap()
                .command
                .as_parts()
                .input
                .as_parts()
                .body
                .as_str(),
            BODY
        );
        let reopened = open(&path, &url, id).await;
        assert!(matches!(
            reopened
                .claim_mailbox_delivery(key1, &policy_name)
                .await
                .unwrap(),
            MailboxClaimProgress::RecoveryRequired(_)
        ));
        assert!(reopened.pending_mailbox_original(command1).is_none());
        assert_eq!(claims.load(Ordering::SeqCst), 1);
        std::fs::write(
            &policy_path,
            serde_json::to_vec(&policy(tenant, role, sender)).unwrap(),
        )
        .unwrap();
        *pause.lock().unwrap() = Some(key2);
        let claimant = node.clone();
        let name = policy_name.clone();
        let lost = tokio::spawn(async move { claimant.claim_mailbox_delivery(key2, &name).await });
        tokio::time::timeout(Duration::from_secs(5), started.notified())
            .await
            .unwrap();
        lost.abort();
        assert!(lost.await.unwrap_err().is_cancelled());
        release.notify_one();
        assert!(node.pending_mailbox_original(command2).is_none());
        let replay = node
            .claim_mailbox_delivery(key2, &policy_name)
            .await
            .unwrap();
        assert!(
            matches!(replay,MailboxClaimProgress::Metadata(ref metadata) if matches!(metadata.result(),MailboxWireMetadataResult::ClaimKnown {command_id,..} if *command_id==command2))
        );
        assert!(node.pending_mailbox_original(command2).is_none());
        assert!(reader.mailbox_command(command2).await.unwrap().is_none());
        assert_eq!(claims.load(Ordering::SeqCst), 3);
        assert_eq!(receipts.load(Ordering::SeqCst), 1);
        node.channel()
            .install_mailbox_lease_for_test(TOKEN.into(), 8);
        let recovery = node
            .claim_mailbox_delivery(key2, &policy_name)
            .await
            .unwrap();
        assert!(
            matches!(recovery,MailboxClaimProgress::RecoveryRequired(ref history) if history.context.lease_epoch==7 && history.command_id.is_none())
        );
        assert_eq!(
            claims.load(Ordering::SeqCst),
            3,
            "replacement context cannot rewrite intent or send Claim"
        );
        assert!(node
            .journal()
            .mailbox_attempt(command1)
            .await
            .unwrap()
            .is_none());
        faults.close().await;
        println!("actual Node Claim witness: protected missing/disabled/invalid opt-in no RPC, committed captured context before Claim, original registered before blocked body write/cancel and resumed without second Claim even if policy later absent; full body before Receipt. Lost original response replays metadata/no owner; reopened bound history and replacement-epoch unbound intent return recovery/no new original or intent rewrite. Controlled lease/state/HTTP/file SQLite, no attempt/hold/provider/issuer/TLS/actual server/full feature qualification");
    });
    let result = exercise.await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    result.unwrap();
}
