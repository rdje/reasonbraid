use super::*;
use crate::{
    Journal, MailboxClaimProgress, MailboxInspectionError, MailboxLiveStage,
    MailboxOriginalHistory, MailboxOriginalObservation, MailboxPreparationError, MailboxRecorded,
    MailboxWireOperation, MailboxWireRequest, NodeState,
};
use axum::{body::to_bytes, extract::Request, routing::post, Json, Router};
use reasonbraid_core::{
    AgentRoleId, AuthorizationRecordId, MailboxCommandId, NodeId, RequestId, TenantId,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use std::time::Duration;

const TOKEN: &str = "controlled-private-closure-token";
fn resources() -> Value {
    json!({"calls":1,"input_tokens":10,"output_tokens":10,"wall_clock_seconds":60})
}
fn frame(
    key: RequestId,
    command: MailboxCommandId,
    tenant: TenantId,
    role: AgentRoleId,
    sender: AgentRoleId,
    issued: UtcTimestamp,
    expiry: UtcTimestamp,
) -> Value {
    let root = format!("input-{command}");
    json!({"channel_version":9,"result":{"kind":"original","request_id":key,"command":{
        "command_id":command,"input":{"tenant_id":tenant,"message_id":root,"sender_role":sender,"recipient_role":role,
            "kind":"question","body":"closure exact\r\nbody","created_at":issued.checked_add_millis(-1_000).unwrap(),"expires_at":expiry},
        "root":{"root_message_id":root,"input_depth":0,"limits":{"per_attempt":resources(),"per_root":resources(),
            "max_reply_depth":1,"max_concurrent":1,"issued_at":issued.checked_add_millis(-1_000).unwrap(),"expires_at":expiry}},
        "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources(),"issued_at":issued,"expires_at":expiry},
        "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}})
}

fn observed_attempt(observation: &MailboxOriginalObservation) -> &crate::MailboxAttemptSnapshot {
    let MailboxOriginalHistory::Command {
        attempt: Some(attempt),
        ..
    } = &observation.history
    else {
        panic!("expected checked historical attempt")
    };
    attempt
}

// Local compiler condition is visible to the per-file route census too.
#[cfg(test)]
#[tokio::test]
async fn closure_and_inspection_keep_live_intent_and_historical_uncertainty_separate() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-closure", "first-intent").unwrap();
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
    let policy = json!({"version":1,"enabled":true,"disclose_full_input":true,"tenant_id":tenant,"recipient_role":role,
        "allowed_senders":[sender],"allowed_kinds":["question"],"runtime_profile":"target/unopened-closure/runtime.json",
        "provider_profile":"target/unopened-closure/provider.json","max_input_bytes":65536,"max_answer_bytes":65536,
        "limits":{"per_attempt":resources(),"per_root":resources(),"max_reply_depth":1,"max_concurrent":1,
            "issued_at":UtcTimestamp::now().checked_add_millis(-60_000).unwrap(),"expires_at":UtcTimestamp::now().checked_add_millis(1_200_000).unwrap()}});
    std::fs::write(&policy_path, serde_json::to_vec(&policy).unwrap()).unwrap();
    let issued = UtcTimestamp::now().checked_add_millis(-500).unwrap();
    let expiry = UtcTimestamp::now().checked_add_millis(600_000).unwrap();
    let keys = [RequestId::new(), RequestId::new(), RequestId::new()];
    let commands = [
        MailboxCommandId::new(),
        MailboxCommandId::new(),
        MailboxCommandId::new(),
    ];
    let frames: BTreeMap<_, _> = keys
        .into_iter()
        .zip(commands)
        .map(|(key, command)| {
            (
                key,
                frame(key, command, tenant, role, sender, issued, expiry),
            )
        })
        .collect();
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
    let now = UtcTimestamp::now();
    node.journal()
        .record_server_time(now, now, now)
        .await
        .unwrap();
    let reader = Journal::open_readonly(&path).await.unwrap();
    let checks = Arc::new(AtomicUsize::new(0));
    let requests = Arc::new(AtomicUsize::new(0));
    let (check_count, request_count, controller) =
        (checks.clone(), requests.clone(), reader.clone());
    let router=Router::new().route("/v1/nodes/mailbox",post(move |request:Request| {
        let (frames,check_count,request_count,controller)=(frames.clone(),check_count.clone(),request_count.clone(),controller.clone());
        async move {
            request_count.fetch_add(1,Ordering::SeqCst);
            let bytes=to_bytes(request.into_body(),crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let request=MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token,TOKEN);
            let response=match request.as_parts().operation {
                MailboxWireOperation::Claim {request_id}=>{
                    assert!(controller.mailbox_claim(request_id).await.unwrap().is_some());
                    frames.get(&request_id).unwrap().clone()
                }
                MailboxWireOperation::Receipt {command_id}=>{
                    assert!(controller.mailbox_command(command_id).await.unwrap().is_some());
                    json!({"channel_version":9,"result":{"kind":"received","command_id":command_id,"exposed_at":issued,"received_at":UtcTimestamp::now(),"replayed":false}})
                }
                MailboxWireOperation::CheckStart {command_id}=>{
                    check_count.fetch_add(1,Ordering::SeqCst);
                    json!({"channel_version":9,"result":{"kind":"start_checked","command_id":command_id,"tenant_id":tenant,"recipient_role":role,"node_id":id,"lease_epoch":7,
                        "checked_at":UtcTimestamp::now(),"handle_authorization_id":AuthorizationRecordId::new(),"send_authorization_id":AuthorizationRecordId::new()}})
                }
                _=>panic!("closure must send no report or provider request"),
            };Json(response)
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let exercise = tokio::spawn(async move {
        let counts = node.journal().counts().await.unwrap();
        let absent = node
            .inspect_mailbox_original(MailboxCommandId::new())
            .await
            .unwrap();
        assert_eq!(absent.live, None);
        assert_eq!(absent.history, MailboxOriginalHistory::Unrecorded);
        let mut originals = Vec::new();
        for key in keys {
            let MailboxClaimProgress::Original { original, .. } = node
                .claim_mailbox_delivery(key, &policy_name)
                .await
                .unwrap()
            else {
                panic!("expected actual original")
            };
            originals.push(original);
        }
        let original = &originals[0];
        let retained = node.inspect_mailbox_original(commands[0]).await.unwrap();
        assert_eq!(retained.live, Some(MailboxLiveStage::Retained));
        assert!(matches!(
            retained.history,
            MailboxOriginalHistory::Command { attempt: None, .. }
        ));
        assert!(!format!("{retained:?}").contains("closure exact"));
        let prepared = node
            .prepare_mailbox_original(original, &policy_name)
            .await
            .unwrap();
        let hold = prepared.local_hold().clone();
        let recorded = node.inspect_mailbox_original(commands[0]).await.unwrap();
        assert_eq!(recorded.live, Some(MailboxLiveStage::AttemptRecorded));
        assert_eq!(observed_attempt(&recorded).attempt_id, hold.attempt_id);
        assert_eq!(
            observed_attempt(&recorded).status,
            ProviderAttemptState::Prepared
        );
        let second = node
            .prepare_mailbox_original(&originals[1], &policy_name)
            .await
            .unwrap();
        let second_hold = second.local_hold().clone();
        let writer = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let closing = node.clone();
        let retained = node.pending_mailbox_original(commands[0]).unwrap();
        let pending = tokio::spawn(async move {
            closing
                .close_mailbox_original_before_dispatch(
                    &retained,
                    MailboxBeforeDispatchReason::LocalAdmissionRefused,
                )
                .await
        });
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
        let intent = original
            .original
            .preparation
            .lock()
            .await
            .closure
            .as_ref()
            .unwrap()
            .clone();
        assert_eq!(intent.report.attempt_id, hold.attempt_id);
        assert!(!intent.recorded);
        let canceled = node.inspect_mailbox_original(commands[0]).await.unwrap();
        assert_eq!(canceled.live, Some(MailboxLiveStage::Closing));
        assert_eq!(
            observed_attempt(&canceled).status,
            ProviderAttemptState::Prepared
        );
        *node.state.write().await = NodeState::Offline;
        assert!(matches!(
            node.close_mailbox_original_before_dispatch(
                original,
                MailboxBeforeDispatchReason::RuntimeUnavailable
            )
            .await,
            Err(MailboxCloseError::ReasonChanged)
        ));
        sqlx::query("CREATE TRIGGER owned_mailbox_closure_fault BEFORE INSERT ON mailbox_outgoing_reports BEGIN SELECT RAISE(ABORT,'owned closure fault'); END")
            .execute(&writer).await.unwrap();
        assert!(
            matches!(node.close_mailbox_original_before_dispatch(original,MailboxBeforeDispatchReason::LocalAdmissionRefused).await,
            Err(MailboxCloseError::Journal(ref error)) if matches!(**error,MailboxJournalError::Storage(_)))
        );
        let before = reader.mailbox_attempt(commands[0]).await.unwrap().unwrap();
        assert_eq!(before.status, ProviderAttemptState::Prepared);
        assert!(before.report_event_id.is_none());
        assert!(reader.mailbox_report(commands[0]).await.unwrap().is_none());
        let bindings: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_report_bindings WHERE command_id=?")
                .bind(commands[0].to_string())
                .fetch_one(&writer)
                .await
                .unwrap();
        assert_eq!(bindings, 0);
        let failed = node.inspect_mailbox_original(commands[0]).await.unwrap();
        assert_eq!(failed, canceled);
        sqlx::query("DROP TRIGGER owned_mailbox_closure_fault")
            .execute(&writer)
            .await
            .unwrap();
        sqlx::query("CREATE TRIGGER owned_unused_settlement_fault BEFORE INSERT ON mailbox_local_settlements BEGIN SELECT RAISE(ABORT,'owned unused settlement fault'); END")
            .execute(&writer).await.unwrap();
        assert!(
            matches!(node.close_mailbox_original_before_dispatch(original,
            MailboxBeforeDispatchReason::LocalAdmissionRefused).await,
            Err(MailboxCloseError::Journal(ref error)) if matches!(**error,MailboxJournalError::Storage(_)))
        );
        assert_eq!(
            reader.mailbox_attempt(commands[0]).await.unwrap().unwrap(),
            before
        );
        assert!(reader.mailbox_report(commands[0]).await.unwrap().is_none());
        let pending_root = reader
            .mailbox_local_root(
                tenant,
                role,
                &original.data().command().as_parts().root.root_message_id,
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(pending_root.held, hold.held);
        assert_eq!(pending_root.slots, 1);
        let marker: Option<i64> = sqlx::query_scalar(
            "SELECT local_settlement_recorded FROM mailbox_attempts WHERE command_id=?",
        )
        .bind(commands[0].to_string())
        .fetch_one(&writer)
        .await
        .unwrap();
        assert_eq!(marker, None);
        sqlx::query("DROP TRIGGER owned_unused_settlement_fault")
            .execute(&writer)
            .await
            .unwrap();
        let closed = node
            .close_mailbox_original_before_dispatch(
                original,
                MailboxBeforeDispatchReason::LocalAdmissionRefused,
            )
            .await
            .unwrap();
        let saved = closed.saved_report().clone();
        assert_eq!(saved.event_id, intent.event);
        assert_eq!(saved.report, intent.report);
        assert_eq!(saved.recorded_at, intent.at);
        assert_eq!(saved.disposition, MailboxReportDisposition::Ordinary);
        assert_eq!(saved.report.usage.as_ref().unwrap().calls, Some(0));
        assert_eq!(saved.report.usage.as_ref().unwrap().input_tokens, Some(0));
        assert_eq!(saved.report.usage.as_ref().unwrap().output_tokens, Some(0));
        assert_eq!(
            saved.report.usage.as_ref().unwrap().wall_clock_seconds,
            Some(0)
        );
        let terminal = reader.mailbox_attempt(commands[0]).await.unwrap().unwrap();
        assert_eq!(terminal.status, ProviderAttemptState::FailedBeforeDispatch);
        assert_eq!(terminal.transitions.len(), 2);
        assert_eq!(terminal.updated_at, intent.at);
        let observed_closed = node.inspect_mailbox_original(commands[0]).await.unwrap();
        assert_eq!(observed_closed.live, Some(MailboxLiveStage::ClosedLocally));
        assert_eq!(observed_attempt(&observed_closed), &terminal);
        let repeated = node
            .close_mailbox_original_before_dispatch(
                original,
                MailboxBeforeDispatchReason::LocalAdmissionRefused,
            )
            .await
            .unwrap();
        assert_eq!(repeated.saved_report(), &saved);
        assert!(closed.original().is_retained_by(&node));
        assert_eq!(
            reader.mailbox_attempt(commands[0]).await.unwrap().unwrap(),
            terminal
        );
        assert_eq!(
            reader
                .mailbox_local_hold(commands[0])
                .await
                .unwrap()
                .unwrap(),
            hold
        );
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
        assert_eq!(root.slots, 0);
        let zero = reasonbraid_core::MailboxResources {
            calls: 0,
            input_tokens: 0,
            output_tokens: 0,
            wall_clock_seconds: 0,
        };
        assert_eq!(root.held, zero);
        assert_eq!(root.charged, zero);
        let settlements: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
                .bind(commands[0].to_string())
                .fetch_one(&writer)
                .await
                .unwrap();
        assert_eq!(settlements, 1);
        assert!(matches!(
            node.prepare_mailbox_original(prepared.original(), &policy_name)
                .await,
            Err(MailboxPreparationError::Closing)
        ));
        let closed_attach = node
            .attach_mailbox_host(prepared, &policy_name)
            .await
            .unwrap_err();
        assert!(matches!(
            closed_attach.error(),
            crate::MailboxHostError::Closing
        ));
        assert!(node.pending_mailbox_host(commands[0]).await.is_none());
        assert_eq!(checks.load(Ordering::SeqCst), 2);
        assert_eq!(requests.load(Ordering::SeqCst), 8);
        // A caller's earlier Prepared read cannot authorize a later write after
        // Dispatch wins. The strict writer must enforce the state in its own tx.
        let precheck = reader.mailbox_attempt(commands[1]).await.unwrap().unwrap();
        assert_eq!(precheck.status, ProviderAttemptState::Prepared);
        node.journal()
            .record_mailbox_dispatch(commands[1], second_hold.attempt_id, UtcTimestamp::now())
            .await
            .unwrap();
        let dispatched = node.inspect_mailbox_original(commands[1]).await.unwrap();
        assert_eq!(dispatched.live, Some(MailboxLiveStage::AttemptRecorded));
        assert_eq!(
            observed_attempt(&dispatched).status,
            ProviderAttemptState::Dispatched
        );
        assert_eq!(
            reader
                .mailbox_attempt(commands[1])
                .await
                .unwrap()
                .unwrap()
                .status,
            ProviderAttemptState::Dispatched,
            "inspection must not perform a recovery transition"
        );
        let report = MailboxReport {
            command_id: commands[1],
            attempt_id: second_hold.attempt_id,
            outcome: MailboxOutcome::KnownFailure {
                reason: MailboxFailureReason::LocalAdmissionRefused,
            },
            usage: saved.report.usage.clone(),
        };
        let event = EventId::new();
        assert!(matches!(
            node.journal()
                .record_mailbox_before_dispatch_report(event, &report, UtcTimestamp::now())
                .await,
            Err(MailboxJournalError::Conflict)
        ));
        assert!(matches!(
            node.close_mailbox_original_before_dispatch(
                &originals[1],
                MailboxBeforeDispatchReason::LocalAdmissionRefused
            )
            .await,
            Err(MailboxCloseError::History)
        ));
        let unknown = node
            .journal()
            .recover_mailbox_attempt(commands[1], UtcTimestamp::now())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(unknown.status, ProviderAttemptState::OutcomeUnknown);
        let observed_unknown = node.inspect_mailbox_original(commands[1]).await.unwrap();
        assert_eq!(observed_unknown.live, Some(MailboxLiveStage::Closing));
        assert_eq!(observed_attempt(&observed_unknown), &unknown);
        let reopened = Node::open(
            &path,
            &url,
            id.to_string(),
            vec![1, 2],
            rcgen::KeyPair::generate().unwrap(),
        )
        .await
        .unwrap();
        let historical_unknown = reopened
            .inspect_mailbox_original(commands[1])
            .await
            .unwrap();
        assert_eq!(historical_unknown.live, None);
        assert_eq!(historical_unknown.history, observed_unknown.history);
        assert_eq!(
            reader.mailbox_attempt(commands[1]).await.unwrap().unwrap(),
            unknown
        );
        assert!(matches!(
            node.close_mailbox_original_before_dispatch(
                &originals[1],
                MailboxBeforeDispatchReason::LocalAdmissionRefused
            )
            .await,
            Err(MailboxCloseError::History)
        ));
        assert_eq!(
            reader
                .mailbox_local_hold(commands[1])
                .await
                .unwrap()
                .unwrap(),
            second_hold
        );
        let data_root = reader
            .mailbox_local_root(
                tenant,
                role,
                &originals[1]
                    .data()
                    .command()
                    .as_parts()
                    .root
                    .root_message_id,
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(data_root.held, second_hold.held);
        assert_eq!(data_root.charged, zero);
        assert_eq!(data_root.slots, 1);
        assert!(reader.mailbox_report(commands[1]).await.unwrap().is_none());
        // General report DATA remains able to record a known postdispatch
        // outcome; it supplies no actual completion proof and credits no hold.
        assert_eq!(
            node.journal()
                .record_mailbox_report(
                    event,
                    &report,
                    MailboxReportDisposition::Ordinary,
                    UtcTimestamp::now()
                )
                .await
                .unwrap(),
            MailboxRecorded::New
        );
        assert_eq!(
            reader
                .mailbox_attempt(commands[1])
                .await
                .unwrap()
                .unwrap()
                .status,
            ProviderAttemptState::FailedKnown
        );
        assert_eq!(
            reader
                .mailbox_local_hold(commands[1])
                .await
                .unwrap()
                .unwrap(),
            second_hold
        );
        assert_eq!(
            reader
                .mailbox_local_root(
                    tenant,
                    role,
                    &originals[1]
                        .data()
                        .command()
                        .as_parts()
                        .root
                        .root_message_id
                )
                .await
                .unwrap()
                .unwrap(),
            data_root
        );
        // No preparation/hold or current schedulability is required to refuse a
        // third actual original locally. No protected profile is opened.
        let unused = node
            .close_mailbox_original_before_dispatch(
                &originals[2],
                MailboxBeforeDispatchReason::InputUnsupported,
            )
            .await
            .unwrap();
        assert!(reader
            .mailbox_local_hold(commands[2])
            .await
            .unwrap()
            .is_none());
        assert_eq!(
            unused.saved_report().report.outcome,
            MailboxOutcome::KnownFailure {
                reason: MailboxFailureReason::InputUnsupported
            }
        );
        let historical_closed = reopened
            .inspect_mailbox_original(commands[0])
            .await
            .unwrap();
        assert_eq!(historical_closed.live, None);
        assert_eq!(historical_closed.history, observed_closed.history);
        assert!(reopened.pending_mailbox_original(commands[0]).is_none());
        assert_eq!(
            reopened
                .journal()
                .mailbox_local_root(
                    tenant,
                    role,
                    &original.data().command().as_parts().root.root_message_id
                )
                .await
                .unwrap()
                .unwrap(),
            root
        );
        assert!(matches!(
            reopened
                .close_mailbox_original_before_dispatch(
                    original,
                    MailboxBeforeDispatchReason::LocalAdmissionRefused
                )
                .await,
            Err(MailboxCloseError::ForeignOriginal)
        ));
        assert!(!format!("{closed:?}").contains(TOKEN));
        assert_eq!(node.journal().counts().await.unwrap(), counts);
        // Confirmed missing report is never recreated from the live frozen DATA.
        sqlx::query("DELETE FROM mailbox_outgoing_reports WHERE event_id=?")
            .bind(saved.event_id.to_string())
            .execute(&writer)
            .await
            .unwrap();
        assert!(
            matches!(node.close_mailbox_original_before_dispatch(original,MailboxBeforeDispatchReason::LocalAdmissionRefused).await,
            Err(MailboxCloseError::Journal(ref error)) if matches!(**error,MailboxJournalError::Incomplete))
        );
        assert!(matches!(node.inspect_mailbox_original(commands[0]).await,
            Err(MailboxInspectionError::Journal(ref error)) if matches!(**error, MailboxJournalError::Incomplete)));
        assert!(
            matches!(reopened.inspect_mailbox_original(commands[0]).await,
            Err(MailboxInspectionError::Journal(ref error)) if matches!(**error, MailboxJournalError::Incomplete))
        );
        assert_eq!(requests.load(Ordering::SeqCst), 8);
        let remaining: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_outgoing_reports WHERE event_id=?")
                .bind(saved.event_id.to_string())
                .fetch_one(&writer)
                .await
                .unwrap();
        assert_eq!(remaining, 0);
        writer.close().await;
        drop(reader);
        drop(reopened);
        drop(node);
        println!("Node closure/inspection witness: actual never-hosted original/first attempt/event/zero report survive blocked-write cancel and atomic report/settlement faults; Offline exact retry releases local held resources/slot once at zero charge, immutable full hold/admission/first timestamp remain. Inspection/reopen supplies no owner/credit; public DATA and possible dispatch remain held, no-hold refusal creates none, missing confirmed history refuses repair. No provider/profile/report RPC/input ACK/central settlement; controlled HTTP+SQLite only, no full feature qualification");
    });
    let result = exercise.await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    result.unwrap();
}

mod controller_terminal_closed;
