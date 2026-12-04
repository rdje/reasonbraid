use super::*;
use crate::{
    HostBudgetLimits, Journal, MailboxBeforeDispatchReason, MailboxClaimProgress,
    MailboxCloseError, MailboxHostCallPhase, MailboxHostError, MailboxHostLocalPhase,
    MailboxLiveStage, MailboxWireRequest, NodeState,
};
use axum::{body::to_bytes, extract::Request, routing::post, Json, Router};
use chrono::{DateTime, TimeDelta, Utc};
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
const OFFSET_MS: i64 = 5000;
#[cfg(unix)]
mod start_controller;
mod terminal_cycle_custody;
fn server_now() -> DateTime<Utc> {
    Utc::now() + TimeDelta::milliseconds(OFFSET_MS)
}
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
    node.channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 7);
    *node.state.write().await = NodeState::Schedulable;
    let now = Utc::now();
    node.journal()
        .record_server_time(
            (now + TimeDelta::milliseconds(OFFSET_MS)).into(),
            now.into(),
            now.into(),
        )
        .await
        .unwrap();
    node
}

// Compiler-enforced local test scope is also visible to the per-file census.
#[cfg(test)]
#[tokio::test]
async fn preparation_and_host_attach_retain_one_origin_cut_and_hold_without_reconstructing_rows() {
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
    let mut data = policy(tenant, role, sender);
    let base = fixture
        .path()
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    data["runtime_profile"] = json!(format!("{base}/unopened-runtime.json"));
    data["provider_profile"] = json!(format!("{base}/unopened-provider.json"));
    assert!(!fixture.join("unopened-runtime.json").exists());
    assert!(!fixture.join("unopened-provider.json").exists());
    std::fs::write(&policy_path, serde_json::to_vec(&data).unwrap()).unwrap();
    let issued = server_now() - TimeDelta::milliseconds(500);
    let expiry = server_now() + TimeDelta::minutes(10);
    let frame = json!({"channel_version":9,"result":{"kind":"original","request_id":key,"command":{
        "command_id":command,"input":{"tenant_id":tenant,"message_id":"input","sender_role":sender,"recipient_role":role,
            "kind":"question","body":"preparation exact\r\nbody","created_at":issued-TimeDelta::seconds(1),"expires_at":expiry},
        "root":{"root_message_id":"input","input_depth":0,"limits":{"per_attempt":resources(),"per_root":resources(),
            "max_reply_depth":1,"max_concurrent":1,"issued_at":issued-TimeDelta::seconds(1),"expires_at":expiry}},
        "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources(),"issued_at":issued,"expires_at":expiry},
        "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}});
    let (key2, command2) = (RequestId::new(), MailboxCommandId::new());
    let mut frame2 = frame.clone();
    frame2["result"]["request_id"] = json!(key2);
    frame2["result"]["command"]["command_id"] = json!(command2);
    frame2["result"]["command"]["input"]["message_id"] = json!("input2");
    frame2["result"]["command"]["root"]["root_message_id"] = json!("input2");
    frame2["result"]["command"]["reservation"]["reservation_id"] =
        json!(reasonbraid_core::MailboxReservationId::new());
    let (key3, command3) = (RequestId::new(), MailboxCommandId::new());
    let mut frame3 = frame2.clone();
    frame3["result"]["request_id"] = json!(key3);
    frame3["result"]["command"]["command_id"] = json!(command3);
    frame3["result"]["command"]["input"]["message_id"] = json!("input3");
    frame3["result"]["command"]["root"]["root_message_id"] = json!("input3");
    frame3["result"]["command"]["reservation"]["reservation_id"] =
        json!(reasonbraid_core::MailboxReservationId::new());
    let (key4, command4) = (RequestId::new(), MailboxCommandId::new());
    let mut frame4 = frame3.clone();
    frame4["result"]["request_id"] = json!(key4);
    frame4["result"]["command"]["command_id"] = json!(command4);
    frame4["result"]["command"]["input"]["message_id"] = json!("input4");
    frame4["result"]["command"]["root"]["root_message_id"] = json!("input4");
    frame4["result"]["command"]["reservation"]["reservation_id"] =
        json!(reasonbraid_core::MailboxReservationId::new());
    let (key5, command5) = (RequestId::new(), MailboxCommandId::new());
    let mut frame5 = frame4.clone();
    frame5["result"]["request_id"] = json!(key5);
    frame5["result"]["command"]["command_id"] = json!(command5);
    frame5["result"]["command"]["input"]["message_id"] = json!("input5");
    frame5["result"]["command"]["root"]["root_message_id"] = json!("input5");
    frame5["result"]["command"]["reservation"]["reservation_id"] =
        json!(reasonbraid_core::MailboxReservationId::new());
    let (key6, command6) = (RequestId::new(), MailboxCommandId::new());
    let mut frame6 = frame5.clone();
    frame6["result"]["request_id"] = json!(key6);
    frame6["result"]["command"]["command_id"] = json!(command6);
    frame6["result"]["command"]["input"]["message_id"] = json!("input6");
    frame6["result"]["command"]["root"]["root_message_id"] = json!("input6");
    frame6["result"]["command"]["reservation"]["reservation_id"] =
        json!(reasonbraid_core::MailboxReservationId::new());
    let (key7, command7) = (RequestId::new(), MailboxCommandId::new());
    let mut frame7 = frame6.clone();
    frame7["result"]["request_id"] = json!(key7);
    frame7["result"]["command"]["command_id"] = json!(command7);
    frame7["result"]["command"]["input"]["message_id"] = json!("input7");
    frame7["result"]["command"]["root"]["root_message_id"] = json!("input7");
    frame7["result"]["command"]["reservation"]["reservation_id"] =
        json!(reasonbraid_core::MailboxReservationId::new());
    let (key8, command8) = (RequestId::new(), MailboxCommandId::new());
    let mut frame8 = frame7.clone();
    frame8["result"]["request_id"] = json!(key8);
    frame8["result"]["command"]["command_id"] = json!(command8);
    frame8["result"]["command"]["input"]["message_id"] = json!("input8");
    frame8["result"]["command"]["root"]["root_message_id"] = json!("input8");
    frame8["result"]["command"]["reservation"]["reservation_id"] =
        json!(reasonbraid_core::MailboxReservationId::new());
    let (key9, command9) = (RequestId::new(), MailboxCommandId::new());
    let mut frame9 = frame8.clone();
    frame9["result"]["request_id"] = json!(key9);
    frame9["result"]["command"]["command_id"] = json!(command9);
    frame9["result"]["command"]["input"]["message_id"] = json!("input9");
    frame9["result"]["command"]["root"]["root_message_id"] = json!("input9");
    frame9["result"]["command"]["reservation"]["reservation_id"] =
        json!(reasonbraid_core::MailboxReservationId::new());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&path, &url, id).await;
    let reader = Journal::open_readonly(&path).await.unwrap();
    let mode = Arc::new(AtomicUsize::new(1));
    let checks = Arc::new(AtomicUsize::new(0));
    let check_at = server_now() + TimeDelta::nanoseconds(789);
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
    let router = Router::new().route(
        "/v1/nodes/mailbox",
        post(move |request: Request| {
            let select = select.clone();
            let count = count.clone();
            let signal = signal.clone();
            let resume = resume.clone();
            let controller = controller.clone();
            let frame = frame.clone();
            let frame2 = frame2.clone();
            let frame3 = frame3.clone();
            let frame4 = frame4.clone();
            let frame5 = frame5.clone();
            let frame6 = frame6.clone();
            let frame7 = frame7.clone();
            let frame8 = frame8.clone();
            let frame9 = frame9.clone();
            let config_path = config_path.clone();
            let config = config.clone();
            async move {
                let bytes = to_bytes(request.into_body(), crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES)
                    .await.unwrap();
                let request = MailboxWireRequest::from_json_slice(&bytes).unwrap();
                assert_eq!(request.as_parts().fencing_token, TOKEN);
                assert_eq!(request.as_parts().lease_epoch, 7);
                let value = match request.as_parts().operation {
                    MailboxWireOperation::Claim { request_id } => {
                        assert!(request_id == key || request_id == key2 || request_id == key3 || request_id == key4 || request_id == key5 || request_id == key6 || request_id == key7 || request_id == key8 || request_id == key9);
                        assert!(controller.mailbox_claim(request_id).await.unwrap().is_some());
                        if request_id == key {
                            frame
                        } else if request_id == key2 {
                            frame2
                        } else if request_id == key3 {
                            frame3
                        } else if request_id == key4 {
                            frame4
                        } else if request_id == key5 {
                            frame5
                        } else if request_id == key6 {
                            frame6
                        } else if request_id == key7 {
                            frame7
                        } else if request_id == key8 {
                            frame8
                        } else {
                            frame9
                        }
                    }
                    MailboxWireOperation::Receipt { command_id } => {
                        assert!(command_id == command || command_id == command2 || command_id == command3 || command_id == command4 || command_id == command5 || command_id == command6 || command_id == command7 || command_id == command8 || command_id == command9);
                        assert!(controller.mailbox_command(command_id).await.unwrap().is_some());
                        json!({"channel_version":9,"result":{
                            "kind":"received","command_id":command_id,"exposed_at":issued,
                            "received_at":server_now(),"replayed":false
                        }})
                    }
                    MailboxWireOperation::CheckStart { command_id } => {
                        assert!(command_id == command || command_id == command2 || command_id == command3 || command_id == command4 || command_id == command5 || command_id == command6 || command_id == command7 || command_id == command8 || command_id == command9);
                        count.fetch_add(1, Ordering::SeqCst);
                        let attempt = controller.mailbox_attempt(command_id).await.unwrap().unwrap();
                        assert_eq!(attempt.status, ProviderAttemptState::Prepared);
                        assert!(controller.mailbox_local_hold(command_id).await.unwrap().is_some());
                        match select.load(Ordering::SeqCst) {
                            1 => {
                                signal.notify_one();
                                resume.notified().await;
                            }
                            2 => return Json(json!({"channel_version":9,"result":{
                                "kind":"denied","authorization_id":AuthorizationRecordId::new()
                            }})),
                            3 => {
                                let mut revoked = config;
                                revoked["enabled"] = json!(false);
                                std::fs::write(&config_path, serde_json::to_vec(&revoked).unwrap()).unwrap();
                            }
                            _ => {}
                        }
                        json!({"channel_version":9,"result":{
                            "kind":"start_checked","command_id":command_id,"tenant_id":tenant,
                            "recipient_role":role,"node_id":id,"lease_epoch":7,"checked_at":check_at,
                            "handle_authorization_id":AuthorizationRecordId::new(),
                            "send_authorization_id":AuthorizationRecordId::new()
                        }})
                    }
                    _ => panic!("unexpected operation"),
                };
                Json(value)
            }
        }),
    );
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
        assert_eq!(prepared.server_checked_at(), UtcTimestamp::from(check_at));
        assert!(prepared.original().is_retained_by(&node));
        let repeated = node
            .prepare_mailbox_original(&original, &policy_name)
            .await
            .unwrap();
        assert_eq!(repeated.local_hold(), &hold);
        assert_eq!(repeated.server_checked_at(), UtcTimestamp::from(check_at));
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
        *node.state.write().await = NodeState::Schedulable;
        let third = node
            .prepare_mailbox_original(&original, &policy_name)
            .await
            .unwrap();
        let foreign = other
            .attach_mailbox_host(third, &policy_name)
            .await
            .unwrap_err();
        assert!(matches!(foreign.error(), MailboxHostError::ForeignOriginal));
        let (_, third) = foreign.into_parts();
        *node.state.write().await = NodeState::Offline;
        let offline = node
            .attach_mailbox_host(third, &policy_name)
            .await
            .unwrap_err();
        assert!(matches!(offline.error(), MailboxHostError::NotSchedulable));
        let (_, third) = offline.into_parts();
        *node.state.write().await = NodeState::Schedulable;
        let writer = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let attaching = node.clone();
        let name = policy_name.clone();
        let pending =
            tokio::spawn(async move { attaching.attach_mailbox_host(repeated, &name).await });
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if original.original.preparation.try_lock().is_err() {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        pending.abort();
        assert!(pending.await.unwrap_err().is_cancelled());
        block.rollback().await.unwrap();
        assert!(node.pending_mailbox_host(command).await.is_none());
        let host = node
            .attach_mailbox_host(prepared, &policy_name)
            .await
            .unwrap();
        let first_cut = host.monotonic_deadline();
        assert!(host.is_retained_by(&node));
        assert!(!host.is_retained_by(&other));
        assert_eq!(host.local_hold(), &hold);
        assert_eq!(hold.clock_offset_ms, OFFSET_MS);
        assert_eq!(host.local_deadline(), hold.deadline);
        assert_eq!(
            host.run().deadline(),
            UtcTimestamp::from(
                DateTime::<Utc>::from(hold.deadline) + TimeDelta::milliseconds(OFFSET_MS)
            )
        );
        assert!(std::ptr::eq(host.original_data(), original.data()));
        let alias = node.pending_mailbox_host(command).await.unwrap();
        assert!(alias.is_same_host(&host));
        assert_eq!(alias.monotonic_deadline(), first_cut);
        assert_eq!(
            node.inspect_mailbox_original(command).await.unwrap().live,
            Some(MailboxLiveStage::HostAttached)
        );
        let duplicate = node
            .attach_mailbox_host(third, &policy_name)
            .await
            .unwrap_err();
        assert!(matches!(
            duplicate.error(),
            MailboxHostError::AlreadyAttached
        ));
        let (_, third) = duplicate.into_parts();
        assert!(matches!(
            node.prepare_mailbox_original(&original, &policy_name).await,
            Err(MailboxPreparationError::HostAttached)
        ));
        assert!(matches!(
            node.close_mailbox_original_before_dispatch(
                &original,
                MailboxBeforeDispatchReason::LocalAdmissionRefused
            )
            .await,
            Err(MailboxCloseError::HostOwned)
        ));
        host.check_preparation().await.unwrap();
        let mut disabled = data.clone();
        disabled["enabled"] = json!(false);
        std::fs::write(&policy_path, serde_json::to_vec(&disabled).unwrap()).unwrap();
        assert!(matches!(
            host.check_preparation().await,
            Err(MailboxHostError::Budget(_))
        ));
        std::fs::write(&policy_path, serde_json::to_vec(&data).unwrap()).unwrap();
        host.check_preparation().await.unwrap();
        *node.state.write().await = NodeState::Offline;
        assert!(matches!(
            host.check_preparation().await,
            Err(MailboxHostError::NotSchedulable)
        ));
        *node.state.write().await = NodeState::Schedulable;
        assert_eq!(host.monotonic_deadline(), first_cut);
        assert_eq!(
            reader.mailbox_local_hold(command).await.unwrap().unwrap(),
            hold
        );
        assert_eq!(
            reader.mailbox_attempt(command).await.unwrap().unwrap(),
            after
        );
        // Actual aliases share one claim; the returned handle is local intent,
        // never a provider-start or completion permission.
        assert_eq!(host.local_phase().await, MailboxHostLocalPhase::Attached);
        crate::node::mailbox::host::assert_cut_after_final_state_wait(&host).await;
        let (left, right) = tokio::join!(
            host.record_local_start_intent(),
            alias.record_local_start_intent()
        );
        assert_ne!(left.is_ok(), right.is_ok());
        let intent = left.ok().or_else(|| right.ok()).unwrap();
        assert!(intent.attachment().is_same_host(&host));
        assert_eq!(
            host.local_phase().await,
            MailboxHostLocalPhase::IntentRecorded
        );
        assert_eq!(intent.attachment().monotonic_deadline(), first_cut);
        intent.check_local().await.unwrap();
        assert!(matches!(
            alias.record_local_start_intent().await,
            Err(MailboxHostError::LocalIntentClaimed)
        ));
        let marked = reader.mailbox_attempt(command).await.unwrap().unwrap();
        assert_eq!(marked.attempt_id, hold.attempt_id);
        assert_eq!(marked.status, ProviderAttemptState::Dispatched);
        assert_eq!(marked.transitions.len(), 2);
        assert_eq!(
            reader.mailbox_local_hold(command).await.unwrap().unwrap(),
            hold
        );

        // Poll the nested startup/wire control separately from this growing
        // multi-original control. Move and return the same actual owners;
        // no larger test stack or reconstructed owner substitutes for them.
        let (intent, fixture) = {
            let writer = writer.clone();
            let policy_path = policy_path.clone();
            let data = data.clone();
            tokio::spawn(async move {
                crate::node::mailbox::host::assert_original_startup_profile(
                    &intent,
                    &fixture,
                    &writer,
                    &policy_path,
                    &data,
                )
                .await;
                (intent, fixture)
            })
            .await
            .unwrap()
        };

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
        let oversized = HostBudgetLimits::new(
            reasonbraid_core::BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(11),
                output_tokens: Some(2),
                wall_clock_seconds: Some(1),
            },
            1024,
            1024,
        )
        .unwrap();
        assert!(matches!(
            intent.reserve_local_call(oversized).await,
            Err(MailboxHostError::CallCapacity)
        ));
        assert_eq!(intent.retained_call_count().await, 0);
        let (left, right) = tokio::join!(
            intent.reserve_local_call(maximum),
            intent.reserve_local_call(maximum)
        );
        assert_ne!(left.is_ok(), right.is_ok());
        let pending_call = left.ok().or_else(|| right.ok()).unwrap();
        assert_eq!(intent.retained_call_count().await, 1);
        assert_eq!(pending_call.hold().command_id(), command);
        assert_eq!(pending_call.hold().attempt_id(), hold.attempt_id);
        assert_eq!(pending_call.local_phase().await, MailboxHostCallPhase::Held);
        let call_intent = pending_call.record_local_intent().await.unwrap();
        assert_eq!(
            call_intent.local_phase().await,
            MailboxHostCallPhase::IntentRecorded
        );
        assert!(call_intent.recorded_at() >= call_intent.hold().recorded_at());
        call_intent.check_local().await.unwrap();
        let call_intent = {
            let writer = writer.clone();
            tokio::spawn(async move {
                crate::node::mailbox::host::assert_original_source_binding(&call_intent, &writer)
                    .await;
                call_intent
            })
            .await
            .unwrap()
        };
        assert!(matches!(
            intent.reserve_local_call(maximum).await,
            Err(MailboxHostError::CallCapacity)
        ));

        // A different actual host is canceled while its local preparation SQL
        // waits. The claimed lifecycle and original full hold survive abort.
        let MailboxClaimProgress::Original {
            original: cancel_original,
            ..
        } = node
            .claim_mailbox_delivery(key3, &policy_name)
            .await
            .unwrap()
        else {
            panic!("expected third actual original");
        };
        let cancel_prepared = node
            .prepare_mailbox_original(&cancel_original, &policy_name)
            .await
            .unwrap();
        let cancel_hold = cancel_prepared.local_hold().clone();
        let cancel_host = node
            .attach_mailbox_host(cancel_prepared, &policy_name)
            .await
            .unwrap();
        let cancel_cut = cancel_host.monotonic_deadline();
        let cancel_alias = node.pending_mailbox_host(command3).await.unwrap();
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let pending = tokio::spawn(async move { cancel_alias.record_local_start_intent().await });
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if cancel_host.local_phase().await == MailboxHostLocalPhase::IntentClaimed {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        pending.abort();
        assert!(pending.await.unwrap_err().is_cancelled());
        block.rollback().await.unwrap();
        assert_eq!(
            cancel_host.local_phase().await,
            MailboxHostLocalPhase::IntentClaimed
        );
        assert!(matches!(
            cancel_host.record_local_start_intent().await,
            Err(MailboxHostError::LocalIntentClaimed)
        ));
        assert!(node
            .pending_mailbox_host(command3)
            .await
            .unwrap()
            .is_same_host(&cancel_host));
        assert_eq!(cancel_host.monotonic_deadline(), cancel_cut);
        assert_eq!(
            reader.mailbox_local_hold(command3).await.unwrap().unwrap(),
            cancel_hold
        );
        let canceled = reader.mailbox_attempt(command3).await.unwrap().unwrap();
        assert_eq!(canceled.status, ProviderAttemptState::Prepared);
        assert_eq!(canceled.transitions.len(), 1);
        drop(cancel_original);

        // Cancel an actual call allocation before its DATA write can acquire
        // SQLite. The original slot remains counted even though no row exists.
        let MailboxClaimProgress::Original {
            original: allocation_original,
            ..
        } = node
            .claim_mailbox_delivery(key4, &policy_name)
            .await
            .unwrap()
        else {
            panic!("expected fourth actual original");
        };
        let allocation_prepared = node
            .prepare_mailbox_original(&allocation_original, &policy_name)
            .await
            .unwrap();
        let allocation_hold = allocation_prepared.local_hold().clone();
        let allocation_host = node
            .attach_mailbox_host(allocation_prepared, &policy_name)
            .await
            .unwrap();
        let allocation_intent =
            Arc::new(allocation_host.record_local_start_intent().await.unwrap());
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let allocating = allocation_intent.clone();
        let pending = tokio::spawn(async move { allocating.reserve_local_call(maximum).await });
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if allocation_intent.retained_call_count().await == 1 {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        pending.abort();
        assert!(pending.await.unwrap_err().is_cancelled());
        block.rollback().await.unwrap();
        assert_eq!(allocation_intent.retained_call_count().await, 1);
        assert!(matches!(
            allocation_intent.reserve_local_call(maximum).await,
            Err(MailboxHostError::CallCapacity)
        ));
        let absent: i64 =
            sqlx::query_scalar("SELECT count(*) FROM mailbox_host_call_holds WHERE command_id=?")
                .bind(command4.to_string())
                .fetch_one(&writer)
                .await
                .unwrap();
        assert_eq!(absent, 0);
        assert_eq!(
            reader.mailbox_local_hold(command4).await.unwrap().unwrap(),
            allocation_hold
        );
        assert_eq!(
            reader
                .mailbox_attempt(command4)
                .await
                .unwrap()
                .unwrap()
                .status,
            ProviderAttemptState::Dispatched
        );
        crate::node::mailbox::host::assert_canceled_startup_profile(
            &allocation_intent,
            &fixture,
            &writer,
        )
        .await;
        assert_eq!(
            reader.mailbox_local_hold(command4).await.unwrap().unwrap(),
            allocation_hold
        );
        drop(allocation_original);

        #[cfg(unix)]
        {
            let MailboxClaimProgress::Original {
                original: native_original,
                ..
            } = node
                .claim_mailbox_delivery(key5, &policy_name)
                .await
                .unwrap()
            else {
                panic!("expected actual native-start original")
            };
            let prepared = node
                .prepare_mailbox_original(&native_original, &policy_name)
                .await
                .unwrap();
            let native_hold = prepared.local_hold().clone();
            let host = node
                .attach_mailbox_host(prepared, &policy_name)
                .await
                .unwrap();
            let native_cut = host.monotonic_deadline();
            let intent = host.record_local_start_intent().await.unwrap();
            crate::node::mailbox::host::assert_canceled_mailbox_child_startup(&intent, &fixture)
                .await;
            assert_eq!(host.monotonic_deadline(), native_cut);
            assert_eq!(
                reader.mailbox_local_hold(command5).await.unwrap().unwrap(),
                native_hold
            );
        }

        #[cfg(unix)]
        {
            let MailboxClaimProgress::Original {
                original: send_original,
                ..
            } = node
                .claim_mailbox_delivery(key6, &policy_name)
                .await
                .unwrap()
            else {
                panic!("expected actual input-send original")
            };
            let prepared = node
                .prepare_mailbox_original(&send_original, &policy_name)
                .await
                .unwrap();
            let send_hold = prepared.local_hold().clone();
            let host = node
                .attach_mailbox_host(prepared, &policy_name)
                .await
                .unwrap();
            let send_cut = host.monotonic_deadline();
            let intent = host.record_local_start_intent().await.unwrap();
            crate::node::mailbox::host::assert_canceled_mailbox_input_send(&intent, &fixture).await;
            assert_eq!(host.monotonic_deadline(), send_cut);
            assert_eq!(
                reader.mailbox_local_hold(command6).await.unwrap().unwrap(),
                send_hold
            );
        }

        #[cfg(unix)]
        {
            let MailboxClaimProgress::Original {
                original: ready_original,
                ..
            } = node
                .claim_mailbox_delivery(key7, &policy_name)
                .await
                .unwrap()
            else {
                panic!("expected actual missing-Ready original")
            };
            let prepared = node
                .prepare_mailbox_original(&ready_original, &policy_name)
                .await
                .unwrap();
            let ready_hold = prepared.local_hold().clone();
            let host = node
                .attach_mailbox_host(prepared, &policy_name)
                .await
                .unwrap();
            let ready_cut = host.monotonic_deadline();
            let intent = host.record_local_start_intent().await.unwrap();
            crate::node::mailbox::host::assert_missing_mailbox_ready(&intent, &fixture).await;
            assert_eq!(host.monotonic_deadline(), ready_cut);
            assert_eq!(
                reader.mailbox_local_hold(command7).await.unwrap().unwrap(),
                ready_hold
            );
        }

        #[cfg(unix)]
        {
            let MailboxClaimProgress::Original {
                original: source_original,
                ..
            } = node
                .claim_mailbox_delivery(key8, &policy_name)
                .await
                .unwrap()
            else {
                panic!("expected actual incomplete-source original")
            };
            let prepared = node
                .prepare_mailbox_original(&source_original, &policy_name)
                .await
                .unwrap();
            let source_hold = prepared.local_hold().clone();
            let host = node
                .attach_mailbox_host(prepared, &policy_name)
                .await
                .unwrap();
            let source_cut = host.monotonic_deadline();
            let intent = host.record_local_start_intent().await.unwrap();
            crate::node::mailbox::host::assert_canceled_mailbox_sources(&intent, &fixture, &writer)
                .await;
            assert_eq!(host.monotonic_deadline(), source_cut);
            assert_eq!(
                reader.mailbox_local_hold(command8).await.unwrap().unwrap(),
                source_hold
            );
        }

        let binding_intent = {
            // Keep this new original's async control on a separately polled,
            // joined task. The enclosing multi-original control's debug poll
            // frame otherwise exhausts the default stack in its nested wire
            // checks before reaching this exercise (native crash/prologue).
            let node = node.clone();
            let policy_name = policy_name.clone();
            let reader = reader.clone();
            let writer = writer.clone();
            tokio::spawn(async move {
                let MailboxClaimProgress::Original {
                    original: binding_original,
                    ..
                } = node
                    .claim_mailbox_delivery(key9, &policy_name)
                    .await
                    .unwrap()
                else {
                    panic!("actual source-binding original required");
                };
                let prepared = node
                    .prepare_mailbox_original(&binding_original, &policy_name)
                    .await
                    .unwrap();
                let binding_hold = prepared.local_hold().clone();
                let host = node
                    .attach_mailbox_host(prepared, &policy_name)
                    .await
                    .unwrap();
                let intent = host.record_local_start_intent().await.unwrap();
                let call = intent
                    .reserve_local_call(maximum)
                    .await
                    .unwrap()
                    .record_local_intent()
                    .await
                    .unwrap();
                crate::node::mailbox::host::assert_canceled_source_binding(Arc::new(call), &writer)
                    .await;
                assert_eq!(
                    reader.mailbox_local_hold(command9).await.unwrap().unwrap(),
                    binding_hold
                );
                assert_eq!(
                    reader
                        .mailbox_attempt(command9)
                        .await
                        .unwrap()
                        .unwrap()
                        .status,
                    ProviderAttemptState::Dispatched
                );
                assert_eq!(intent.retained_call_count().await, 1);
                intent
            })
            .await
            .unwrap()
        };

        // A second actual original's confirmed hold loss is refused, not repaired.
        let MailboxClaimProgress::Original {
            original: missing, ..
        } = node
            .claim_mailbox_delivery(key2, &policy_name)
            .await
            .unwrap()
        else {
            panic!("expected second actual original")
        };
        let missing_prepared = node
            .prepare_mailbox_original(&missing, &policy_name)
            .await
            .unwrap();
        sqlx::query("DELETE FROM mailbox_local_holds WHERE command_id=?")
            .bind(command2.to_string())
            .execute(&writer)
            .await
            .unwrap();
        let refused = node
            .attach_mailbox_host(missing_prepared, &policy_name)
            .await
            .unwrap_err();
        assert!(matches!(refused.error(), MailboxHostError::Budget(_)));
        assert!(node.pending_mailbox_host(command2).await.is_none());
        let missing_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_holds WHERE command_id=?")
                .bind(command2.to_string())
                .fetch_one(&writer)
                .await
                .unwrap();
        assert_eq!(missing_count, 0);
        drop(refused);
        drop(missing);
        let reopened = open(&path, &url, id).await;
        assert!(reopened.pending_mailbox_original(command).is_none());
        assert!(reopened.pending_mailbox_host(command).await.is_none());
        tokio::spawn(crate::node::mailbox::host::assert_unknown_report(
            node.clone(),
            reopened,
            binding_intent,
            command3,
            writer.clone(),
        ))
        .await
        .unwrap();
        assert_eq!(node.journal().counts().await.unwrap(), counts);
        assert_eq!(
            checks.load(Ordering::SeqCst),
            if cfg!(unix) { 14 } else { 10 }
        );
        assert!(!format!("{host:?}").contains(TOKEN));
        let weak = Arc::downgrade(&node.mailbox);
        drop(third);
        drop(original);
        drop(node);
        assert!(
            weak.upgrade().is_none(),
            "actual host context must not keep registry in an ownership cycle"
        );
        assert!(matches!(
            host.check_preparation().await,
            Err(MailboxHostError::RuntimeGone)
        ));
        assert_eq!(host.monotonic_deadline(), first_cut);
        assert!(matches!(
            intent.check_local().await,
            Err(MailboxHostError::RuntimeGone)
        ));
        assert!(matches!(
            call_intent.check_local().await,
            Err(MailboxHostError::RuntimeGone)
        ));
        drop(call_intent);
        drop(allocation_intent);
        drop(allocation_host);
        drop(intent);
        drop(cancel_host);
        drop(alias);
        drop(host);
        writer.close().await;
        println!("actual mailbox host attachment witness: one actual receive/private attempt/full hold, foreign/Offline/duplicate/old-alias/marked-loss refuse, canceled SQL wait creates no lost or replacement host, actual live aliases preserve first local/server(+5000ms)/monotonic cuts and full ledger; local policy revoke refuses without credit, rows on reopen create no host, weak registry releases despite retained host. One original local intent marker, canceled SQL wait retains claimed phase/full hold; no producer/new reservation/source-origin/current server permit/completion/accounting proof; controlled lease/state/HTTP+SQLite, no issuer/VM/host execution/full feature qualification");
        println!("Node preparation witness: actual original/receipt, one private attempt/full hold retained through canceled server check; current denial and policy revoked during RPC refuse without credit; retry/repeat keeps same attempt/hold/one admission and Prepared-only history, foreign runtime/Offline refuse. Preparation observations grant no dispatch/producer/continuing permission, controlled current lease/state/clock/controller+SQLite, no issuer/TLS/actual server/host/full feature qualification");
    });
    let result = exercise.await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    result.unwrap();
}

#[cfg(unix)]
mod mailbox_native_ready;
