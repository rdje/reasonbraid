use super::*;
use crate::{MailboxRecorded, NodeState};
use axum::{body::to_bytes, extract::Request, routing::post, Json, Router};
use reasonbraid_core::{
    AgentRoleId, AuthorizationRecordId, MailboxCommandId, NodeId, RequestId, TenantId,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};

const TOKEN: &str = "controlled-private-delivery-token";
const BODY: &str = "delivery exact\r\nbody";
const T0: &str = "2000-01-01T00:00:00Z";
const T1: &str = "2000-01-01T00:00:01Z";
fn frame(key: RequestId, command: MailboxCommandId, tenant: TenantId, role: AgentRoleId) -> Value {
    let resources = json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1});
    let input = format!("input-{command}");
    json!({"channel_version":9,"result":{"kind":"original","request_id":key,"command":{
        "command_id":command,"input":{"tenant_id":tenant,"message_id":input,"sender_role":AgentRoleId::new(),
            "recipient_role":role,"kind":"question","body":BODY,"created_at":T0,"expires_at":T1},
        "root":{"root_message_id":input,"input_depth":0,"limits":{"per_attempt":resources,"per_root":resources,
            "max_reply_depth":1,"max_concurrent":1,"issued_at":T0,"expires_at":T1}},
        "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources,"issued_at":T0,"expires_at":T1},
        "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}})
}
async fn open(path: &std::path::Path, url: &str, node: NodeId) -> Node {
    let node = Node::open(
        path,
        url,
        node.to_string(),
        vec![1, 2],
        rcgen::KeyPair::generate().unwrap(),
    )
    .await
    .unwrap();
    node.channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 7);
    node
}
async fn claim(
    node: &Node,
    key: RequestId,
    tenant: TenantId,
    role: AgentRoleId,
) -> RetainedMailboxOriginal {
    let capture = node
        .channel()
        .prepare_mailbox_exchange(
            MailboxWireOperation::Claim { request_id: key },
            tenant,
            role,
        )
        .unwrap();
    assert_eq!(
        node.journal()
            .prepare_mailbox_claim(key, &capture.context_data(), Utc::now())
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    let PreparedMailboxExchange::Original(receive) = node
        .channel()
        .send_prepared_mailbox_exchange(capture)
        .await
        .unwrap()
    else {
        panic!("expected actual original")
    };
    node.retain_mailbox_original(receive).unwrap()
}

// Explicit locally: the source census cannot inherit the parent module's cfg.
#[cfg(test)]
#[tokio::test]
async fn actual_delivery_commits_body_before_receipt_and_retains_canceled_or_failed_original() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-delivery", "body-before-receipt")
            .unwrap();
    let path = fixture.join("node.db");
    let (tenant, role, id, key, command) = (
        TenantId::new(),
        AgentRoleId::new(),
        NodeId::new(),
        RequestId::new(),
        MailboxCommandId::new(),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&path, &url, id).await;
    let reader = crate::Journal::open_readonly(&path).await.unwrap();
    let answer = Arc::new(Mutex::new(frame(key, command, tenant, role)));
    let total = Arc::new(AtomicUsize::new(0));
    let visits = Arc::new(Mutex::new(BTreeMap::<MailboxCommandId, usize>::new()));
    let suspend = Arc::new(AtomicBool::new(true));
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (reply, observed, seen, wait, signal, resume) = (
        answer.clone(),
        total.clone(),
        visits.clone(),
        suspend.clone(),
        started.clone(),
        release.clone(),
    );
    let controller = reader.clone();
    let router=Router::new().route("/v1/nodes/mailbox",post(move |request:Request| {
        let (reply,observed,seen,wait,signal,resume,controller)=(reply.clone(),observed.clone(),seen.clone(),wait.clone(),signal.clone(),resume.clone(),controller.clone());
        async move {
            let bytes=to_bytes(request.into_body(),crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let request=crate::MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token,TOKEN);assert_eq!(request.as_parts().lease_epoch,7);
            let value=match &request.as_parts().operation {
                MailboxWireOperation::Claim {request_id} => {
                    let intent=controller.mailbox_claim(*request_id).await.unwrap().unwrap();
                    assert!(intent.command_id.is_none(),"intent committed before Claim");
                    let value=reply.lock().unwrap().clone();value
                }
                MailboxWireOperation::Receipt {command_id} => {
                    let original=controller.mailbox_command(*command_id).await.unwrap().unwrap();
                    assert_eq!(original.command.as_parts().input.as_parts().body.as_str(),BODY,"full committed body visible on independent readonly connection BEFORE Receipt");
                    let replayed={let mut seen=seen.lock().unwrap();let count=seen.entry(*command_id).or_default();*count+=1;*count>1};
                    observed.fetch_add(1,Ordering::SeqCst);
                    if wait.swap(false,Ordering::SeqCst) {signal.notify_one();resume.notified().await;}
                    json!({"channel_version":9,"result":{"kind":"received","command_id":command_id,"exposed_at":T0,"received_at":T1,"replayed":replayed}})
                }
                _=>panic!("unexpected fixture operation"),
            };
            Json(value)
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let root = fixture.path().to_path_buf();
    let exercise = tokio::spawn(async move {
        let counts = node.journal().counts().await.unwrap();
        let original = claim(&node, key, tenant, role).await;
        assert!(node
            .journal()
            .mailbox_command(command)
            .await
            .unwrap()
            .is_none());
        assert_eq!(
            node.record_mailbox_delivery(&original).await.unwrap(),
            MailboxDeliveryProgress::Deferred
        );
        assert!(reader.mailbox_command(command).await.unwrap().is_some());
        assert_eq!(total.load(Ordering::SeqCst), 0);
        *node.state.write().await = NodeState::Schedulable; // Controlled state, not a signed reconciliation claim.
        let sender = node.clone();
        let pending = node.pending_mailbox_original(command).unwrap();
        let delivery = tokio::spawn(async move { sender.record_mailbox_delivery(&pending).await });
        started.notified().await;
        delivery.abort();
        assert!(delivery.await.unwrap_err().is_cancelled());
        assert!(node.pending_mailbox_original(command).is_some());
        assert!(reader
            .mailbox_transport_receipt(command)
            .await
            .unwrap()
            .is_none());
        release.notify_one();
        let MailboxDeliveryProgress::Recorded(receipt) =
            node.record_mailbox_delivery(&original).await.unwrap()
        else {
            panic!("expected saved receipt")
        };
        assert_eq!(
            receipt.exposed_at,
            T0.parse::<chrono::DateTime<Utc>>().unwrap()
        );
        assert_eq!(
            receipt.received_at,
            T1.parse::<chrono::DateTime<Utc>>().unwrap()
        );
        assert_eq!(total.load(Ordering::SeqCst), 2);
        assert_eq!(
            node.record_mailbox_delivery(&original).await.unwrap(),
            MailboxDeliveryProgress::Recorded(receipt.clone())
        );
        assert_eq!(
            total.load(Ordering::SeqCst),
            2,
            "stored receipt causes no new transport"
        );
        assert!(node
            .journal()
            .mailbox_attempt(command)
            .await
            .unwrap()
            .is_none());
        let other = open(&root.join("other.db"), &url, id).await;
        assert!(matches!(
            other.record_mailbox_delivery(&original).await,
            Err(MailboxDeliveryError::ForeignOriginal)
        ));
        assert_eq!(total.load(Ordering::SeqCst), 2);
        let (key2, command2) = (RequestId::new(), MailboxCommandId::new());
        *answer.lock().unwrap() = frame(key2, command2, tenant, role);
        let second = claim(&node, key2, tenant, role).await;
        let faults = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(&path)
                    .foreign_keys(false),
            )
            .await
            .unwrap();
        sqlx::query("CREATE TRIGGER owned_delivery_body_fault BEFORE INSERT ON mailbox_commands BEGIN SELECT RAISE(ABORT,'controlled-private-delivery-fault'); END").execute(&faults).await.unwrap();
        let error = node.record_mailbox_delivery(&second).await.unwrap_err();
        assert!(matches!(error, MailboxDeliveryError::Journal(_)));
        assert!(!format!("{error:?} {error}").contains("controlled-private"));
        assert!(reader.mailbox_command(command2).await.unwrap().is_none());
        assert!(
            reader
                .mailbox_claim(key2)
                .await
                .unwrap()
                .unwrap()
                .command_id
                .is_none(),
            "body fault rolls provisional marker back"
        );
        assert!(node.pending_mailbox_original(command2).is_some());
        assert_eq!(
            total.load(Ordering::SeqCst),
            2,
            "failed body commit sends no Receipt"
        );
        sqlx::query("DROP TRIGGER owned_delivery_body_fault")
            .execute(&faults)
            .await
            .unwrap();
        assert!(matches!(
            node.record_mailbox_delivery(&second).await.unwrap(),
            MailboxDeliveryProgress::Recorded(_)
        ));
        assert_eq!(total.load(Ordering::SeqCst), 3);
        // Fixture-only corruption: an actual retained body cannot repair a marked missing row.
        sqlx::query("DELETE FROM mailbox_commands WHERE command_id=?")
            .bind(command2.to_string())
            .execute(&faults)
            .await
            .unwrap();
        let error = node.record_mailbox_delivery(&second).await.unwrap_err();
        assert!(
            matches!(error,MailboxDeliveryError::Journal(ref error) if matches!(**error,MailboxJournalError::Incomplete))
        );
        assert_eq!(total.load(Ordering::SeqCst), 3);
        let body_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_commands WHERE command_id=?)")
                .bind(command2.to_string())
                .fetch_one(&faults)
                .await
                .unwrap();
        assert!(
            !body_exists,
            "missing marked original is not repaired from live DATA"
        );
        assert!(reader.mailbox_claim(key2).await.is_err());
        sqlx::query("DELETE FROM mailbox_claims WHERE request_id=?")
            .bind(key2.to_string())
            .execute(&faults)
            .await
            .unwrap();
        assert!(
            matches!(node.record_mailbox_delivery(&second).await, Err(MailboxDeliveryError::Journal(ref error)) if matches!(**error, MailboxJournalError::Incomplete))
        );
        let intent_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_claims WHERE request_id=?)")
                .bind(key2.to_string())
                .fetch_one(&faults)
                .await
                .unwrap();
        assert!(
            !intent_exists,
            "delivery never synthesizes missing intent after transport"
        );
        assert_eq!(total.load(Ordering::SeqCst), 3);
        assert_eq!(node.journal().counts().await.unwrap(), counts);
        faults.close().await;
        println!("Node delivery witness: actual captured Claim intent before HTTP, independent readonly full body before Receipt; Offline body save/defer, canceled response retains live owner and retries same command/first times, immutable local receipt avoids extra RPC; body storage fault rolls marker back/no Receipt, wrong runtime/missing intent/marked missing body refuse/no repair or post-hoc intent. No attempt/hold/input ACK/provider; controlled lease/state HTTP, no signed issuer/TLS/actual server/full feature qualification");
    });
    let result = exercise.await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    result.unwrap();
}
