//! Actual loopback transport/SQLite, with seeded report DATA. These fixtures
//! qualify no host completion, signed server authority, provider, reply or ACK.
use super::*;
use crate::{MailboxLocalRoot, NodeState};
use axum::{body::to_bytes, extract::Request, Json, Router};
use reasonbraid_core::{
    AgentRoleId, AuthorizationRecordId, EventId, MailboxBody, MailboxCommandData, MailboxOutcome,
    MailboxReport, MailboxReservationId, MailboxUnknownReason, MailboxUsage, NodeId,
    ProviderAttemptId, RequestId, TenantId,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

const TOKEN: &str = "controlled-private-outbox-token";

#[derive(Default)]
struct Server {
    requests: Mutex<Vec<Value>>,
    receipts: Mutex<BTreeMap<String, Value>>,
    pause: AtomicBool,
    fault: AtomicUsize,
    started: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

async fn server() -> (String, Arc<Server>, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(Server::default());
    let handler = state.clone();
    let app = Router::new().fallback(move |request: Request| {
        let state = handler.clone();
        async move {
            assert_eq!(request.method(), axum::http::Method::POST);
            assert_eq!(request.uri().path(), "/v1/nodes/mailbox");
            let bytes = to_bytes(request.into_body(), crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let decoded = crate::MailboxWireRequest::from_json_slice(&bytes).unwrap();
            let value = serde_json::to_value(&decoded).unwrap();
            let operation = &value["operation"];
            let key = operation["event_id"].as_str().unwrap().to_owned();
            let mut result = {
                let mut receipts = state.receipts.lock().unwrap();
                if let Some(receipt) = receipts.get(&key) {
                    let mut receipt = receipt.clone(); receipt["replayed"] = json!(true); receipt
                } else {
                    let unknown = operation["kind"] == "report_uncertain" || operation["report"]["outcome"]["status"] == "outcome_unknown";
                    let receipt = json!({"kind":"report_accepted","event_id":key,
                        "command_id":operation["report"]["command_id"],"channel_version":9,
                        "state":if unknown {"outcome_unknown"} else {"answered"},
                        "accepted_lease_epoch":value["lease_epoch"],"accepted_at":Utc::now(),"replayed":false});
                    receipts.insert(key, receipt.clone()); receipt
                }
            };
            state.requests.lock().unwrap().push(value);
            if state.pause.load(Ordering::SeqCst) {
                state.started.notify_one(); state.release.notified().await;
            }
            match state.fault.load(Ordering::SeqCst) {
                1 => result["event_id"] = json!(EventId::new()),
                2 => { result["state"] = json!("outcome_unknown"); result["replayed"] = json!(false); },
                3 => result = json!({"kind":"refused","reason":{"code":"conflict"},"authorization_id":null}),
                _ => {}
            }
            Json(json!({"channel_version":9,"result":result}))
        }
    });
    let job = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (url, state, job)
}

async fn open(path: &Path, url: &str, id: NodeId, epoch: i64) -> Node {
    let node = Node::open(
        path,
        url,
        id.to_string(),
        vec![1, 2],
        rcgen::KeyPair::generate().unwrap(),
    )
    .await
    .unwrap();
    node.channel().install_lease_for_test(TOKEN.into(), epoch);
    node
}

async fn writer(path: &Path) -> sqlx::SqlitePool {
    sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(path)
                .foreign_keys(true),
        )
        .await
        .unwrap()
}

struct Seed {
    saved: crate::MailboxSavedReport,
    root: MailboxLocalRoot,
}

async fn seed(
    node: &Node,
    directory: &Path,
    writer: &sqlx::SqlitePool,
    uncertain: bool,
    unknown: bool,
) -> Seed {
    use std::os::unix::fs::PermissionsExt;
    let (tenant, role, sender, command, request, attempt) = (
        TenantId::new(),
        AgentRoleId::new(),
        AgentRoleId::new(),
        MailboxCommandId::new(),
        RequestId::new(),
        ProviderAttemptId::new(),
    );
    let now = Utc::now();
    let resources =
        json!({"calls":1,"input_tokens":10,"output_tokens":10,"wall_clock_seconds":120});
    let limits = json!({"per_attempt":resources,"per_root":resources,"max_reply_depth":1,"max_concurrent":1,
        "issued_at":now-chrono::TimeDelta::minutes(1),"expires_at":now+chrono::TimeDelta::minutes(10)});
    let captured = node
        .channel()
        .prepare_mailbox_exchange(
            MailboxWireOperation::Claim {
                request_id: request,
            },
            tenant,
            role,
        )
        .unwrap();
    let context = captured.context_data();
    let root = format!("msg_{command}");
    let data: MailboxCommandData = serde_json::from_value(json!({"command_id":command,"input":{
        "tenant_id":tenant,"message_id":root,"sender_role":sender,"recipient_role":role,"kind":"question","body":"original input",
        "created_at":now-chrono::TimeDelta::seconds(1),"expires_at":now+chrono::TimeDelta::minutes(5)},
        "root":{"root_message_id":root,"input_depth":0,"limits":limits},
        "reservation":{"reservation_id":MailboxReservationId::new(),"held":resources,
            "issued_at":now-chrono::TimeDelta::seconds(1),"expires_at":now+chrono::TimeDelta::minutes(5)},
        "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":context.lease_epoch})).unwrap();
    node.journal()
        .prepare_mailbox_claim(request, &context, now)
        .await
        .unwrap();
    node.journal()
        .record_mailbox_original(request, &data, now)
        .await
        .unwrap();
    node.journal()
        .prepare_mailbox_attempt(command, attempt, now)
        .await
        .unwrap();
    let policy = directory.join(format!("policy-{command}.json"));
    std::fs::write(&policy, serde_json::to_vec(&json!({"version":1,"enabled":true,"disclose_full_input":true,
        "tenant_id":tenant,"recipient_role":role,"allowed_senders":[sender],"allowed_kinds":["question"],
        "runtime_profile":"target/unopened-outbox/runtime.json","provider_profile":"target/unopened-outbox/provider.json",
        "max_input_bytes":65536,"max_answer_bytes":65536,"limits":limits})).unwrap()).unwrap();
    std::fs::set_permissions(&policy, std::fs::Permissions::from_mode(0o600)).unwrap();
    sqlx::query("INSERT OR REPLACE INTO channel_state(key,value) VALUES('clock_offset_ms','0')")
        .execute(writer)
        .await
        .unwrap();
    let relative = policy
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    let (_, hold) = node
        .journal()
        .reserve_mailbox_local_budget(command, relative)
        .await
        .unwrap();
    node.journal()
        .record_mailbox_budget_dispatch(&hold, relative)
        .await
        .unwrap();
    let body = MailboxBody::new(format!(" \r\n\t{}€ ", "x".repeat(65536 - 8))).unwrap();
    assert_eq!(body.as_str().len(), 65536);
    let report = MailboxReport {
        command_id: command,
        attempt_id: attempt,
        outcome: if unknown {
            MailboxOutcome::OutcomeUnknown {
                reason: MailboxUnknownReason::RecoveryAmbiguous,
            }
        } else {
            MailboxOutcome::Answer { body }
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }),
    };
    node.journal()
        .record_mailbox_report(
            EventId::new(),
            &report,
            if uncertain {
                MailboxReportDisposition::CompletionUncertain
            } else {
                MailboxReportDisposition::Ordinary
            },
            now,
        )
        .await
        .unwrap();
    Seed {
        saved: node
            .journal()
            .mailbox_report(command)
            .await
            .unwrap()
            .unwrap(),
        root: node
            .journal()
            .mailbox_local_root(tenant, role, &data.as_parts().root.root_message_id)
            .await
            .unwrap()
            .unwrap(),
    }
}

async fn unchanged(node: &Node, seed: &Seed) {
    assert_eq!(
        node.journal()
            .mailbox_report(seed.saved.report.command_id)
            .await
            .unwrap()
            .unwrap(),
        seed.saved
    );
    assert_eq!(
        node.journal()
            .mailbox_local_root(
                seed.root.tenant_id,
                seed.root.recipient_role,
                &seed.root.root_message_id
            )
            .await
            .unwrap()
            .unwrap(),
        seed.root
    );
    assert!(node
        .inspect_mailbox_original(seed.saved.report.command_id)
        .await
        .unwrap()
        .live
        .is_none());
}

#[cfg(unix)]
#[tokio::test]
async fn mailbox_report_outbox_preserves_frozen_intent_and_first_acceptance_after_reopen() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-report-outbox", "reopen").unwrap();
    let path = fixture.join("node.db");
    let (url, state, job) = server().await;
    let id = NodeId::new();
    let node = open(&path, &url, id, 7).await;
    let writes = writer(&path).await;
    let seeded = seed(&node, fixture.path(), &writes, false, false).await;
    let command = seeded.saved.report.command_id;
    assert_eq!(
        node.deliver_mailbox_report(command).await.unwrap(),
        MailboxReportDeliveryProgress::Deferred
    );
    assert!(state.requests.lock().unwrap().is_empty());
    // An earlier conservative archive is valid ordinary replay. Keep its first
    // epoch/time even when this client's acceptance is not recorded yet.
    let accepted_at = Utc::now();
    state.receipts.lock().unwrap().insert(seeded.saved.event_id.to_string(), json!({"kind":"report_accepted",
        "event_id":seeded.saved.event_id,"command_id":command,"channel_version":9,"state":"outcome_unknown",
        "accepted_lease_epoch":7,"accepted_at":accepted_at,"replayed":true}));
    state.pause.store(true, Ordering::SeqCst);
    *node.state.write().await = NodeState::Schedulable;
    let controller = node.clone();
    let pending = tokio::spawn(async move { controller.deliver_mailbox_report(command).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), state.started.notified())
        .await
        .unwrap();
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    state.pause.store(false, Ordering::SeqCst);
    state.release.notify_one();
    assert!(node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    unchanged(&node, &seeded).await;
    drop(node);
    let node = open(&path, &url, id, 8).await;
    *node.state.write().await = NodeState::Schedulable;
    let MailboxReportDeliveryProgress::Recorded(first) =
        node.deliver_mailbox_report(command).await.unwrap()
    else {
        panic!("first acceptance required")
    };
    assert_eq!(first.acceptance.accepted_lease_epoch, 7);
    assert_eq!(first.acceptance.accepted_at, accepted_at);
    assert_eq!(
        first.acceptance.state,
        MailboxReportAcceptanceState::OutcomeUnknown
    );
    {
        let requests = state.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0]["operation"], requests[1]["operation"]);
        assert_eq!(requests[0]["lease_epoch"], 7);
        assert_eq!(requests[1]["lease_epoch"], 8);
    }
    unchanged(&node, &seeded).await;
    *node.state.write().await = NodeState::Offline;
    assert_eq!(
        node.deliver_mailbox_report(command).await.unwrap(),
        MailboxReportDeliveryProgress::Recorded(first)
    );
    assert_eq!(state.requests.lock().unwrap().len(), 2);
    *node.state.write().await = NodeState::Schedulable;
    for (uncertain, unknown) in [(true, false), (false, true), (false, false)] {
        let item = seed(&node, fixture.path(), &writes, uncertain, unknown).await;
        let command = item.saved.report.command_id;
        let before = state.requests.lock().unwrap().len();
        let alias = node.clone();
        let (a, b) = tokio::join!(
            node.deliver_mailbox_report(command),
            alias.deliver_mailbox_report(command)
        );
        assert_eq!(a.as_ref().unwrap(), b.as_ref().unwrap());
        let MailboxReportDeliveryProgress::Recorded(receipt) = a.unwrap() else {
            panic!("receipt required")
        };
        assert_eq!(receipt.acceptance.accepted_lease_epoch, 8);
        assert_eq!(
            receipt.acceptance.state,
            if uncertain || unknown {
                MailboxReportAcceptanceState::OutcomeUnknown
            } else {
                MailboxReportAcceptanceState::Answered
            }
        );
        {
            let requests = state.requests.lock().unwrap();
            assert_eq!(requests.len(), before + 1);
            assert_eq!(
                requests.last().unwrap()["operation"]["kind"],
                if uncertain {
                    "report_uncertain"
                } else {
                    "report"
                }
            );
            assert_eq!(
                requests.last().unwrap()["operation"]["report"],
                serde_json::to_value(&item.saved.report).unwrap()
            );
        }
        unchanged(&node, &item).await;
    }
    assert!(node
        .journal()
        .pending_mailbox_reports(None, 16)
        .await
        .unwrap()
        .reports
        .is_empty());
    writes.close().await;
    drop(node);
    job.abort();
    assert!(job.await.unwrap_err().is_cancelled());
}

#[cfg(unix)]
#[tokio::test]
async fn mailbox_report_outbox_refuses_wrong_actor_response_and_preserves_pending_on_fault() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-report-outbox", "refusal").unwrap();
    let path = fixture.join("node.db");
    let (url, state, job) = server().await;
    let node = open(&path, &url, NodeId::new(), 7).await;
    let writes = writer(&path).await;
    let item = seed(&node, fixture.path(), &writes, false, false).await;
    let command = item.saved.report.command_id;
    let foreign = open(&path, &url, NodeId::new(), 7).await;
    *foreign.state.write().await = NodeState::Schedulable;
    assert!(matches!(
        foreign.deliver_mailbox_report(command).await,
        Err(MailboxReportDeliveryError::ForeignNode)
    ));
    assert!(state.requests.lock().unwrap().is_empty());
    drop(foreign);
    *node.state.write().await = NodeState::Schedulable;
    for fault in [1, 2, 3] {
        state.fault.store(fault, Ordering::SeqCst);
        let error = node.deliver_mailbox_report(command).await.unwrap_err();
        if fault == 3 {
            assert!(matches!(error, MailboxReportDeliveryError::Refused(_)));
        } else {
            assert!(matches!(
                error,
                MailboxReportDeliveryError::Channel(MailboxExchangeError::Wire(_))
            ));
        }
        assert!(!format!("{error:?} {error}").contains(TOKEN));
        assert!(node
            .journal()
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .is_none());
        unchanged(&node, &item).await;
    }
    state.fault.store(0, Ordering::SeqCst);
    state.pause.store(true, Ordering::SeqCst);
    let controller = node.clone();
    let pending = tokio::spawn(async move { controller.deliver_mailbox_report(command).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), state.started.notified())
        .await
        .unwrap();
    node.channel()
        .install_lease_for_test("replacement-same-epoch-outbox-token".into(), 7);
    state.pause.store(false, Ordering::SeqCst);
    state.release.notify_one();
    assert!(matches!(
        pending.await.unwrap(),
        Err(MailboxReportDeliveryError::Channel(
            MailboxExchangeError::SessionChanged
        ))
    ));
    assert!(node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    sqlx::query("CREATE TRIGGER outbox_receipt_fault BEFORE INSERT ON mailbox_report_acceptances BEGIN SELECT RAISE(ABORT,'controlled outbox receipt failure'); END").execute(&writes).await.unwrap();
    assert!(matches!(
        node.deliver_mailbox_report(command).await,
        Err(MailboxReportDeliveryError::Journal(_))
    ));
    assert!(node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    unchanged(&node, &item).await;
    sqlx::query("DROP TRIGGER outbox_receipt_fault")
        .execute(&writes)
        .await
        .unwrap();
    assert!(matches!(
        node.deliver_mailbox_report(command).await.unwrap(),
        MailboxReportDeliveryProgress::Recorded(_)
    ));
    unchanged(&node, &item).await;
    let missing = seed(&node, fixture.path(), &writes, true, false).await;
    sqlx::query("DELETE FROM mailbox_outgoing_reports WHERE command_id=?")
        .bind(missing.saved.report.command_id.to_string())
        .execute(&writes)
        .await
        .unwrap();
    let before = state.requests.lock().unwrap().len();
    assert!(matches!(
        node.deliver_mailbox_report(missing.saved.report.command_id)
            .await,
        Err(MailboxReportDeliveryError::Journal(_))
    ));
    assert_eq!(state.requests.lock().unwrap().len(), before);
    writes.close().await;
    drop(node);
    job.abort();
    assert!(job.await.unwrap_err().is_cancelled());
}
