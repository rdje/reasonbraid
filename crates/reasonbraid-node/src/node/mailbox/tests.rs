//! Actual controlled receive + file Node registry; no signed issuer/paid owner.
use super::*;
use crate::{MailboxClaimContext, MailboxRecorded, NodeState, PreparedMailboxExchange};
use axum::{body::to_bytes, extract::Request, routing::post, Json, Router};
use reasonbraid_core::UtcTimestamp;
use reasonbraid_core::{AgentRoleId, AuthorizationRecordId, NodeId, TenantId};
use serde_json::{json, Value};

const TOKEN: &str = "controlled-private-node-retention-token";
const BODY: &str = "retained exact\r\nbody";
struct Fixture {
    tenant: TenantId,
    role: AgentRoleId,
    node: NodeId,
    request: RequestId,
    command: MailboxCommandId,
}
impl Fixture {
    fn new() -> Self {
        Self {
            tenant: TenantId::new(),
            role: AgentRoleId::new(),
            node: NodeId::new(),
            request: RequestId::new(),
            command: MailboxCommandId::new(),
        }
    }
    fn response(&self) -> Value {
        let resources =
            json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1});
        json!({"channel_version":9,"result":{"kind":"original","request_id":self.request,"command":{
            "command_id":self.command,"input":{"tenant_id":self.tenant,"message_id":"input","sender_role":AgentRoleId::new(),
                "recipient_role":self.role,"kind":"question","body":BODY,"created_at":"2000-01-01T00:00:00Z","expires_at":"2000-01-01T00:00:01Z"},
            "root":{"root_message_id":"input","input_depth":0,"limits":{"per_attempt":resources,"per_root":resources,
                "max_reply_depth":2,"max_concurrent":2,"issued_at":"2000-01-01T00:00:00Z","expires_at":"2000-01-01T00:00:01Z"}},
            "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources,"issued_at":"2000-01-01T00:00:00Z","expires_at":"2000-01-01T00:00:01Z"},
            "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}})
    }
    async fn open(&self, path: &std::path::Path, url: &str, node_id: String) -> Node {
        let node = Node::open(
            path,
            url,
            node_id,
            vec![1, 2],
            rcgen::KeyPair::generate().unwrap(),
        )
        .await
        .unwrap();
        node.channel()
            .install_mailbox_lease_for_test(TOKEN.into(), 7);
        node
    }
    async fn receive(&self, node: &Node, key: RequestId) -> MailboxOriginalReceive {
        let result = node
            .channel()
            .prepared_mailbox_exchange(
                crate::MailboxWireOperation::Claim { request_id: key },
                self.tenant,
                self.role,
            )
            .await
            .unwrap();
        let PreparedMailboxExchange::Original(receive) = result else {
            panic!("fixture did not return actual original")
        };
        receive
    }
}

// The product-route census reads this source independently of its parent module.
#[cfg(test)]
#[tokio::test]
async fn live_retention_survives_canceled_consumers_and_is_never_restored_from_journal_data() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-retention", "live-custody")
            .unwrap();
    let root = fixture.path().to_path_buf();
    let f = Fixture::new();
    let answer = Arc::new(Mutex::new(f.response()));
    let captured = answer.clone();
    let router = Router::new().route(
        "/v1/nodes/mailbox",
        post(move |request: Request| {
            let captured = captured.clone();
            async move {
                let body = to_bytes(
                    request.into_body(),
                    crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES,
                )
                .await
                .unwrap();
                let request = crate::MailboxWireRequest::from_json_slice(&body).unwrap();
                assert_eq!(request.as_parts().fencing_token, TOKEN);
                assert_eq!(request.as_parts().lease_epoch, 7);
                let response = captured.lock().unwrap().clone();
                Json(response)
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    // Keep server ownership outside assertion/panic scope, then always reap it.
    let exercise = tokio::spawn(async move {
        let path = root.join("node.db");
        let node = f.open(&path, &url, f.node.to_string()).await;
        let other = f
            .open(&root.join("independent.db"), &url, f.node.to_string())
            .await;
        let wrong_node = f
            .open(&root.join("other-node.db"), &url, NodeId::new().to_string())
            .await;
        assert_eq!(node.state().await, NodeState::Offline);
        let counts = node.journal().counts().await.unwrap();
        let receive = f.receive(&node, f.request).await;
        let error = wrong_node.retain_mailbox_original(receive).unwrap_err();
        assert_eq!(error.reason(), MailboxRetainRefusal::WrongNode);
        let receive = error.into_original();
        assert!(receive.was_received_by(node.channel()));
        let error = other.retain_mailbox_original(receive).unwrap_err();
        assert_eq!(error.reason(), MailboxRetainRefusal::WrongChannel);
        assert!(!format!("{error:?} {error}").contains(TOKEN));
        let retained = node.retain_mailbox_original(error.into_original()).unwrap();
        assert_eq!(retained.request_id(), f.request);
        assert_eq!(retained.command_id(), f.command);
        assert!(retained.is_retained_by(&node));
        assert!(retained.is_retained_by(&node.clone()));
        assert!(!retained.is_retained_by(&other));
        assert!(!format!("{retained:?}").contains(BODY));
        assert!(node
            .journal()
            .mailbox_claim(f.request)
            .await
            .unwrap()
            .is_none());
        assert_eq!(node.journal().counts().await.unwrap(), counts);
        // Cancellation drops the consumer's only handle, never the registry's receive.
        let ready = Arc::new(tokio::sync::Notify::new());
        let signal = ready.clone();
        let consumer = tokio::spawn(async move {
            let _retained = retained;
            signal.notify_one();
            std::future::pending::<()>().await;
        });
        ready.notified().await;
        consumer.abort();
        assert!(consumer.await.unwrap_err().is_cancelled());
        let clone = node.clone();
        let resumed = clone.pending_mailbox_original(f.command).unwrap();
        assert!(resumed.is_retained_by(&node));
        assert_eq!(
            resumed
                .data()
                .command()
                .as_parts()
                .input
                .as_parts()
                .body
                .as_str(),
            BODY
        );
        let second = node.pending_mailbox_original(f.command).unwrap();
        assert!(std::ptr::eq(resumed.data(), second.data()));
        drop(second);
        drop(clone);
        assert!(node.pending_mailbox_original(f.command).is_some());
        // A controlled peer deliberately returns an impossible second Original:
        // this is a consumer refusal check, not server replay qualification.
        let duplicate = f.receive(&node, f.request).await;
        let error = node.retain_mailbox_original(duplicate).unwrap_err();
        assert_eq!(error.reason(), MailboxRetainRefusal::DuplicateCommand);
        assert_eq!(error.into_original().data().request_id(), f.request);
        let mut changed = f.response();
        let another = MailboxCommandId::new();
        changed["result"]["command"]["command_id"] = json!(another);
        *answer.lock().unwrap() = changed;
        let error = node
            .retain_mailbox_original(f.receive(&node, f.request).await)
            .unwrap_err();
        assert_eq!(error.reason(), MailboxRetainRefusal::DuplicateRequest);
        assert_eq!(
            error.into_original().data().command().as_parts().command_id,
            another
        );
        assert!(node.pending_mailbox_original(another).is_none());
        assert!(node.pending_mailbox_original(f.command).is_some());
        let key2 = RequestId::new();
        let command2 = MailboxCommandId::new();
        let mut fresh = f.response();
        fresh["result"]["request_id"] = json!(key2);
        fresh["result"]["command"]["command_id"] = json!(command2);
        *answer.lock().unwrap() = fresh;
        let foreign = f.receive(&other, key2).await;
        let error = node.retain_mailbox_original(foreign).unwrap_err();
        assert_eq!(error.reason(), MailboxRetainRefusal::WrongChannel);
        let foreign = other
            .retain_mailbox_original(error.into_original())
            .unwrap();
        assert!(foreign.is_retained_by(&other));
        assert!(!foreign.is_retained_by(&node));
        // Full coherent historical SQLite DATA still cannot restore live custody.
        let context = MailboxClaimContext {
            tenant_id: f.tenant,
            recipient_role: f.role,
            node_id: f.node.to_string(),
            lease_epoch: 7,
        };
        assert_eq!(
            node.journal()
                .prepare_mailbox_claim(f.request, &context, UtcTimestamp::now())
                .await
                .unwrap(),
            MailboxRecorded::New
        );
        assert_eq!(
            node.journal()
                .record_mailbox_original(f.request, resumed.data().command(), UtcTimestamp::now())
                .await
                .unwrap(),
            MailboxRecorded::New
        );
        let reopened = f.open(&path, &url, f.node.to_string()).await;
        assert!(reopened
            .journal()
            .mailbox_command(f.command)
            .await
            .unwrap()
            .is_some());
        assert!(reopened.pending_mailbox_original(f.command).is_none());
        assert!(!resumed.is_retained_by(&reopened));
        drop(resumed);
        drop(node);
        assert_eq!(reopened.state().await, NodeState::Offline);
        println!("Node original retention witness: actual controlled HTTP receive consumed synchronously, exact body retained outside canceled/dropped handles, Node clones share live original; wrong node/family and duplicate command/request return actual rejected receive; independent/reopened Node cannot recover registry from coherent SQLite15 DATA. Offline/expired original retained as custody only; no journal/receipt/ACK/budget/start/closure or paid producer permission from registration; no signed issuer/server interoperability/host/full feature qualification");
    });
    let result = exercise.await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    result.unwrap();
}
