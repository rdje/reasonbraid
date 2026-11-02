use super::*;
use crate::{Journal, MailboxClaimProgress, MailboxWireRequest, NodeState};
use axum::{body::to_bytes, extract::Request, routing::post, Json, Router};
use chrono::TimeDelta;
use reasonbraid_core::{
    AgentRoleId, AuthorizationRecordId, MailboxCommandId, NodeId, RequestId, TenantId,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use std::time::Duration;

const TOKEN: &str = "controlled-private-preparation-token";
fn resources() -> Value {
    json!({"calls":1,"input_tokens":10,"output_tokens":10,"wall_clock_seconds":60})
}
fn policy(tenant: TenantId, role: AgentRoleId, sender: AgentRoleId) -> Value {
    json!({"version":1,"enabled":true,"disclose_full_input":true,"tenant_id":tenant,"recipient_role":role,
        "allowed_senders":[sender],"allowed_kinds":["question"],"runtime_profile":"target/unopened-preparation/runtime.json",
        "provider_profile":"target/unopened-preparation/provider.json","max_input_bytes":65536,"max_answer_bytes":65536,
        "limits":{"per_attempt":resources(),"per_root":resources(),"max_reply_depth":1,"max_concurrent":1,
            "issued_at":Utc::now()-TimeDelta::minutes(1),"expires_at":Utc::now()+TimeDelta::minutes(20)}})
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
    node.channel().install_lease_for_test(TOKEN.into(), 7);
    *node.state.write().await = NodeState::Schedulable;
    let now = Utc::now();
    node.journal()
        .record_server_time(now, now, now)
        .await
        .unwrap();
    node
}

// Compiler-enforced local test scope is also visible to the per-file census.
#[cfg(test)]
#[tokio::test]
async fn preparation_retains_attempt_and_full_hold_across_cancel_and_rechecks_policy_and_server() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-preparation", "retained-attempt")
            .unwrap();
    let path = fixture.join("node.db");
    let policy_path = fixture.join("policy.json");
    let policy_name = policy_path
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let (tenant, role, sender, id, key, command) = (
        TenantId::new(),
        AgentRoleId::new(),
        AgentRoleId::new(),
        NodeId::new(),
        RequestId::new(),
        MailboxCommandId::new(),
    );
    let data = policy(tenant, role, sender);
    std::fs::write(&policy_path, serde_json::to_vec(&data).unwrap()).unwrap();
    let issued = Utc::now() - TimeDelta::milliseconds(500);
    let expiry = Utc::now() + TimeDelta::minutes(10);
    let frame = json!({"channel_version":9,"result":{"kind":"original","request_id":key,"command":{
        "command_id":command,"input":{"tenant_id":tenant,"message_id":"input","sender_role":sender,"recipient_role":role,
            "kind":"question","body":"preparation exact\r\nbody","created_at":issued-TimeDelta::seconds(1),"expires_at":expiry},
        "root":{"root_message_id":"input","input_depth":0,"limits":{"per_attempt":resources(),"per_root":resources(),
            "max_reply_depth":1,"max_concurrent":1,"issued_at":issued-TimeDelta::seconds(1),"expires_at":expiry}},
        "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources(),"issued_at":issued,"expires_at":expiry},
        "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}});
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&path, &url, id).await;
    let reader = Journal::open_readonly(&path).await.unwrap();
    let mode = Arc::new(AtomicUsize::new(1));
    let checks = Arc::new(AtomicUsize::new(0));
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (select, count, signal, resume, controller, config_path, config) = (
        mode.clone(),
        checks.clone(),
        started.clone(),
        release.clone(),
        reader.clone(),
        policy_path.clone(),
        data.clone(),
    );
    let router=Router::new().route("/v1/nodes/mailbox",post(move |request:Request| {
        let (select,count,signal,resume,controller,frame,config_path,config)=(select.clone(),count.clone(),signal.clone(),resume.clone(),controller.clone(),frame.clone(),config_path.clone(),config.clone());
        async move {
            let bytes=to_bytes(request.into_body(),crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();let request=MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token,TOKEN);assert_eq!(request.as_parts().lease_epoch,7);
            let value=match request.as_parts().operation {
                MailboxWireOperation::Claim {request_id}=>{assert_eq!(request_id,key);assert!(controller.mailbox_claim(key).await.unwrap().is_some());frame}
                MailboxWireOperation::Receipt {command_id}=>{assert_eq!(command_id,command);assert!(controller.mailbox_command(command).await.unwrap().is_some());json!({"channel_version":9,"result":{"kind":"received","command_id":command,"exposed_at":issued,"received_at":Utc::now(),"replayed":false}})}
                MailboxWireOperation::CheckStart {command_id}=>{
                    assert_eq!(command_id,command);count.fetch_add(1,Ordering::SeqCst);
                    let attempt=controller.mailbox_attempt(command).await.unwrap().unwrap();assert_eq!(attempt.status,ProviderAttemptState::Prepared);
                    assert!(controller.mailbox_local_hold(command).await.unwrap().is_some());
                    match select.load(Ordering::SeqCst) {
                        1=>{signal.notify_one();resume.notified().await;}
                        2=>return Json(json!({"channel_version":9,"result":{"kind":"denied","authorization_id":AuthorizationRecordId::new()}})),
                        3=>{let mut revoked=config;revoked["enabled"]=json!(false);std::fs::write(&config_path,serde_json::to_vec(&revoked).unwrap()).unwrap();}
                        _=>{}
                    }
                    json!({"channel_version":9,"result":{"kind":"start_checked","command_id":command,"tenant_id":tenant,"recipient_role":role,"node_id":id,"lease_epoch":7,
                        "checked_at":Utc::now(),"handle_authorization_id":AuthorizationRecordId::new(),"send_authorization_id":AuthorizationRecordId::new()}})
                }
                _=>panic!("unexpected operation"),
            };Json(value)
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let other_path = fixture.join("other.db");
    let exercise = tokio::spawn(async move {
        let MailboxClaimProgress::Original { original, .. } = node
            .claim_mailbox_delivery(key, &policy_name)
            .await
            .unwrap()
        else {
            panic!("expected actual original")
        };
        let counts = node.journal().counts().await.unwrap();
        let preparing = node.clone();
        let retained = node.pending_mailbox_original(command).unwrap();
        let name = policy_name.clone();
        let pending =
            tokio::spawn(async move { preparing.prepare_mailbox_original(&retained, &name).await });
        tokio::time::timeout(Duration::from_secs(5), started.notified())
            .await
            .unwrap();
        let attempt = reader.mailbox_attempt(command).await.unwrap().unwrap();
        let hold = reader.mailbox_local_hold(command).await.unwrap().unwrap();
        assert_eq!(hold.attempt_id, attempt.attempt_id);
        assert_eq!(hold.held.calls, 1);
        assert_eq!(hold.held.wall_clock_seconds, 60);
        pending.abort();
        assert!(pending.await.unwrap_err().is_cancelled());
        release.notify_one();
        assert!(node.pending_mailbox_original(command).is_some());
        mode.store(2, Ordering::SeqCst);
        assert!(matches!(
            node.prepare_mailbox_original(&original, &policy_name).await,
            Err(MailboxPreparationError::Refused(_))
        ));
        assert_eq!(
            reader.mailbox_local_hold(command).await.unwrap().unwrap(),
            hold
        );
        mode.store(3, Ordering::SeqCst);
        assert!(
            matches!(node.prepare_mailbox_original(&original,&policy_name).await,Err(MailboxPreparationError::Budget(ref error)) if matches!(**error,MailboxBudgetError::Refused(crate::MailboxBudgetRefusal::InputMismatch)))
        );
        assert_eq!(
            reader.mailbox_local_hold(command).await.unwrap().unwrap(),
            hold
        );
        std::fs::write(&policy_path, serde_json::to_vec(&data).unwrap()).unwrap();
        mode.store(0, Ordering::SeqCst);
        let prepared = node
            .prepare_mailbox_original(&original, &policy_name)
            .await
            .unwrap();
        assert_eq!(prepared.local_hold(), &hold);
        assert!(prepared.original().is_retained_by(&node));
        let repeated = node
            .prepare_mailbox_original(&original, &policy_name)
            .await
            .unwrap();
        assert_eq!(repeated.local_hold(), &hold);
        let root = reader
            .mailbox_local_root(
                tenant,
                role,
                &original.data().command().as_parts().root.root_message_id,
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(root.admissions, 1);
        assert_eq!(root.slots, 1);
        assert_eq!(root.held, hold.held);
        let after = reader.mailbox_attempt(command).await.unwrap().unwrap();
        assert_eq!(after.attempt_id, attempt.attempt_id);
        assert_eq!(after.status, ProviderAttemptState::Prepared);
        assert_eq!(after.transitions.len(), 1);
        let other = open(&other_path, &url, id).await;
        assert!(matches!(
            other
                .prepare_mailbox_original(&original, &policy_name)
                .await,
            Err(MailboxPreparationError::ForeignOriginal)
        ));
        *node.state.write().await = NodeState::Offline;
        assert!(matches!(
            node.prepare_mailbox_original(&original, &policy_name).await,
            Err(MailboxPreparationError::NotSchedulable)
        ));
        assert_eq!(node.journal().counts().await.unwrap(), counts);
        assert_eq!(checks.load(Ordering::SeqCst), 5);
        assert!(!format!("{prepared:?}").contains(TOKEN));
        println!("Node preparation witness: actual original/receipt, one private attempt/full hold retained through canceled server check; current denial and policy revoked during RPC refuse without credit; retry/repeat keeps same attempt/hold/one admission and Prepared-only history, foreign runtime/Offline refuse. No dispatch/producer/continuing permission, controlled current lease/state/clock/controller+SQLite, no issuer/TLS/actual server/host/full feature qualification");
    });
    let result = exercise.await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    result.unwrap();
}
