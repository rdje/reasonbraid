//! Retained actual startup future with a real SQLite wait; no native launch.
use super::*;
mod host_cycle_custody;
mod prehost_checks;
mod prehost_refusal;
mod refusal_finish;

#[cfg(test)]
#[tokio::test]
async fn original_startup_controller_keeps_canceled_observer_and_first_result() {
    for stop in [false, true] {
        run(stop, ControllerCase::Startup).await;
    }
}

#[cfg(test)]
#[tokio::test]
async fn original_startup_controller_reports_unknown_without_replacing_first_failure() {
    for stop in [false, true] {
        run(stop, ControllerCase::UnknownReport).await;
    }
}

#[cfg(test)]
#[tokio::test]
async fn original_controller_terminal_requires_joined_accepted_choice_and_keeps_unknown_holds() {
    for stop in [false, true] {
        run(stop, ControllerCase::Retirement).await;
    }
}

#[cfg(test)]
#[tokio::test]
async fn original_controller_retirement_evicts_after_commit_and_reconciles_lost_observation() {
    for stop in [false, true] {
        run(stop, ControllerCase::CommitCanceled).await;
    }
}

#[cfg(test)]
#[tokio::test]
async fn original_host_cycle_retains_failed_startup_and_report_retry() {
    for stop in [false, true] {
        run(stop, ControllerCase::HostCycle).await;
    }
}

#[cfg(test)]
#[tokio::test]
async fn original_host_cycle_delivers_and_retires_after_canceled_observer() {
    for stop in [false, true] {
        run(stop, ControllerCase::HostCycleRetirement).await;
    }
}

#[cfg(test)]
#[tokio::test]
async fn original_cycle_setup_retains_canceled_preparation_and_inputs() {
    for stop in [false, true] {
        run(stop, ControllerCase::Prehost).await;
    }
    run(false, ControllerCase::PrehostReplaced).await;
}

#[cfg(test)]
#[tokio::test]
async fn original_cycle_refusal_preserves_first_choice_across_canceled_storage() {
    for case in [
        ControllerCase::RefusalNeverHosted,
        ControllerCase::RefusalPrepared,
        ControllerCase::RefusalDispatched,
    ] {
        run(false, case).await;
    }
}

#[cfg(test)]
#[tokio::test]
async fn original_cycle_refusal_finishes_accepted_retirement_and_releases_aliases() {
    for case in [
        ControllerCase::RefusalNeverHosted,
        ControllerCase::RefusalPrepared,
        ControllerCase::RefusalDispatched,
    ] {
        run(true, case).await;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ControllerCase {
    RefusalNeverHosted,
    RefusalPrepared,
    RefusalDispatched,
    Prehost,
    PrehostReplaced,
    HostCycleRetirement,
    HostCycle,
    Startup,
    UnknownReport,
    Retirement,
    CommitCanceled,
}

// Local compiler test scope keeps the loopback route out of product censuses.
#[cfg(test)]
async fn run(stop: bool, case: ControllerCase) {
    let report_unknown = case == ControllerCase::UnknownReport;
    let refusal = matches!(
        case,
        ControllerCase::RefusalNeverHosted
            | ControllerCase::RefusalPrepared
            | ControllerCase::RefusalDispatched
    );
    let retire = matches!(
        case,
        ControllerCase::Retirement
            | ControllerCase::CommitCanceled
            | ControllerCase::HostCycleRetirement
            | ControllerCase::Prehost
            | ControllerCase::PrehostReplaced
    ) || (stop && refusal);
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-controller", "startup-future").unwrap();
    let path = fixture.join("node.db");
    let root = reasonbraid_core::repository_root().unwrap();
    let relative = fixture
        .path()
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap();
    let policy_name = format!("{relative}/policy.json");
    let profile_name = format!("{relative}/missing-startup.json");
    let (tenant, role, sender, id, key, command) = (
        TenantId::new(),
        AgentRoleId::new(),
        AgentRoleId::new(),
        NodeId::new(),
        RequestId::new(),
        MailboxCommandId::new(),
    );
    let mut policy_data = policy(tenant, role, sender);
    policy_data["runtime_profile"] = json!(format!("{relative}/runtime.json"));
    policy_data["provider_profile"] = json!(format!("{relative}/provider.json"));
    std::fs::write(
        fixture.join("policy.json"),
        serde_json::to_vec(&policy_data).unwrap(),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(
        fixture.join("policy.json"),
        std::fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    let issued = server_now().checked_add_millis(-500).unwrap();
    let expiry = server_now().checked_add_millis(600_000).unwrap();
    let frame = json!({"channel_version":9,"result":{"kind":"original","request_id":key,"command":{
        "command_id":command,"input":{"tenant_id":tenant,"message_id":"input","sender_role":sender,"recipient_role":role,
        "kind":"question","body":"original startup input","created_at":issued.checked_add_millis(-1_000).unwrap(),"expires_at":expiry},
        "root":{"root_message_id":"input","input_depth":0,"limits":{"per_attempt":resources(),"per_root":resources(),
        "max_reply_depth":1,"max_concurrent":1,"issued_at":issued.checked_add_millis(-1_000).unwrap(),"expires_at":expiry}},
        "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources(),"issued_at":issued,"expires_at":expiry},
        "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}});
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let checks = Arc::new(AtomicUsize::new(0));
    let count = checks.clone();
    let report_gate = Arc::new(host_cycle_custody::ReportGate::default());
    let outbox = report_gate.clone();
    let refusal_gate = Arc::new(refusal_finish::ReportGate::new(
        case == ControllerCase::RefusalDispatched,
    ));
    let refusal_outbox = refusal_gate.clone();
    let report_path = path.clone();
    let app = Router::new().route("/v1/nodes/mailbox", post(move |request: Request| {
        let frame = frame.clone(); let count = count.clone();
        let outbox = outbox.clone(); let report_path = report_path.clone(); let refusal_outbox = refusal_outbox.clone();
        async move {
            let bytes = to_bytes(request.into_body(), crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let decoded = MailboxWireRequest::from_json_slice(&bytes).unwrap();
            if stop && refusal && matches!(decoded.as_parts().operation,crate::MailboxWireOperation::Report { .. }) {
                return Json(refusal_outbox.reply(&report_path,&decoded).await);
            }
            if case == ControllerCase::HostCycleRetirement && matches!(decoded.as_parts().operation,crate::MailboxWireOperation::Report { .. }) {
                return Json(outbox.reply(&report_path,&decoded).await);
            }
            let result = match &decoded.as_parts().operation {
                crate::MailboxWireOperation::Claim { request_id } => { assert_eq!(*request_id, key); return Json(frame); },
                crate::MailboxWireOperation::Receipt { command_id } => { assert_eq!(*command_id, command);
                    json!({"kind":"received","command_id":command,"exposed_at":issued,"received_at":server_now(),"replayed":false}) },
                crate::MailboxWireOperation::CheckStart { command_id } => { assert_eq!(*command_id, command); count.fetch_add(1, Ordering::SeqCst);
                    json!({"kind":"start_checked","command_id":command,"tenant_id":tenant,"recipient_role":role,"node_id":id,"lease_epoch":7,
                        "checked_at":server_now(),"handle_authorization_id":AuthorizationRecordId::new(),"send_authorization_id":AuthorizationRecordId::new()}) },
                _ => panic!("no execution publication expected"),
            };
            Json(json!({"channel_version":9,"result":result}))
        }
    }));
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let node = open(&path, &url, id).await;
    if retire {
        node.journal()
            .prepare_mailbox_controller_claim(
                key,
                &crate::MailboxClaimContext {
                    tenant_id: tenant,
                    recipient_role: role,
                    node_id: id.to_string(),
                    lease_epoch: 7,
                },
                server_now(),
            )
            .await
            .unwrap();
    }
    let MailboxClaimProgress::Original { original, .. } = node
        .claim_mailbox_delivery(key, &policy_name)
        .await
        .unwrap()
    else {
        panic!("actual original required");
    };
    if matches!(
        case,
        ControllerCase::RefusalNeverHosted
            | ControllerCase::RefusalPrepared
            | ControllerCase::RefusalDispatched
    ) {
        prehost_refusal::assert_refusal(
            &node,
            original,
            &fixture,
            &policy_name,
            &profile_name,
            case,
            stop.then_some(&*refusal_gate),
        )
        .await;
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        drop(node);
        server.abort();
        assert!(server.await.unwrap_err().is_cancelled());
        return;
    }
    if matches!(
        case,
        ControllerCase::Prehost | ControllerCase::PrehostReplaced
    ) {
        prehost_checks::assert_setup(
            &node,
            original,
            &fixture,
            &policy_name,
            &profile_name,
            stop,
            case == ControllerCase::PrehostReplaced,
        )
        .await;
        assert_eq!(checks.load(Ordering::SeqCst), if stop { 0 } else { 1 });
        drop(node);
        server.abort();
        assert!(server.await.unwrap_err().is_cancelled());
        return;
    }
    let prepared = node
        .prepare_mailbox_original(&original, &policy_name)
        .await
        .unwrap();
    let host = node
        .attach_mailbox_host(prepared, &policy_name)
        .await
        .unwrap();
    let intent = host.record_local_start_intent().await.unwrap();
    if retire {
        assert!(matches!(
            node.retire_mailbox_controller(&host).await,
            Err(MailboxHostError::TerminalReportIncomplete)
        ));
        let foreign = open(&path, &url, id).await;
        assert!(matches!(
            foreign.retire_mailbox_controller(&host).await,
            Err(MailboxHostError::ForeignOriginal)
        ));
    }
    let hold = host.local_hold().clone();
    let cut = host.monotonic_deadline();
    if matches!(
        case,
        ControllerCase::HostCycle | ControllerCase::HostCycleRetirement
    ) {
        let outbox = (case == ControllerCase::HostCycleRetirement).then_some(report_gate.as_ref());
        host_cycle_custody::assert_cycle(&node, original, &host, intent, &fixture, stop, outbox)
            .await;
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        assert_eq!(host.monotonic_deadline(), cut);
        assert_eq!(
            node.journal()
                .mailbox_local_hold(command)
                .await
                .unwrap()
                .unwrap(),
            hold
        );
        assert!(!fixture.join("missing-startup.json").exists());
        drop(node);
        server.abort();
        assert!(server.await.unwrap_err().is_cancelled());
        return;
    }
    if retire {
        // Let registry removal collect the real Original. Host/intent retain
        // actual closed-root custody but never a strong backreference to it.
        drop(original);
    }
    let mut controller = node
        .mailbox_host_startup_controller(intent, &profile_name)
        .unwrap();
    assert!(controller.result().is_none());
    assert!(matches!(
        controller.next_step_controller(),
        Err(MailboxHostError::StartupIncomplete)
    ));
    assert!(controller.host().is_same_host(&host));
    let maximum = HostBudgetLimits::new(
        reasonbraid_core::BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(1),
            output_tokens: Some(1),
            wall_clock_seconds: Some(1),
        },
        1024,
        1024,
    )
    .unwrap();
    assert!(matches!(
        controller.call_controller(maximum),
        Err(MailboxHostError::StartupIncomplete)
    ));
    let writer = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut observer = Box::pin(controller.start());
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut observer)
            .await
            .is_err()
    );
    drop(observer);
    assert!(controller.result().is_none());
    assert_eq!(
        host.local_startup_phase(),
        crate::MailboxHostStartupPhase::Claimed
    );
    block.rollback().await.unwrap();
    if stop {
        controller.finish_cleanup().await.unwrap();
        assert!(matches!(
            controller.start().await,
            Err(MailboxHostError::Closing)
        ));
    } else {
        let first = controller.start().await.unwrap_err() as *const _ as usize;
        assert!(
            matches!(controller.result(), Some(Err(MailboxHostError::Source(error))) if error.kind() == std::io::ErrorKind::NotFound)
        );
        assert_eq!(
            controller.start().await.unwrap_err() as *const _ as usize,
            first
        );
        if retire {
            node.record_mailbox_host_unknown(&host).await.unwrap();
            assert!(matches!(
                node.retire_mailbox_controller(&host).await,
                Err(MailboxHostError::StartupCleanupIncomplete)
            ));
        }
        controller.finish_cleanup().await.unwrap();
        assert_eq!(
            controller.start().await.unwrap_err() as *const _ as usize,
            first
        );
    }
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    assert_eq!(checks.load(Ordering::SeqCst), 1);
    assert!(matches!(
        controller.call_controller(maximum),
        Err(MailboxHostError::StartupIncomplete)
    ));
    assert_eq!(host.monotonic_deadline(), cut);
    assert_eq!(
        node.journal()
            .mailbox_local_hold(command)
            .await
            .unwrap()
            .unwrap(),
        hold
    );
    assert_eq!(
        node.journal()
            .mailbox_report(command)
            .await
            .unwrap()
            .is_some(),
        retire && !stop
    );
    assert_eq!(
        node.journal()
            .mailbox_attempt(command)
            .await
            .unwrap()
            .unwrap()
            .status,
        if retire && !stop {
            reasonbraid_core::ProviderAttemptState::OutcomeUnknown
        } else {
            reasonbraid_core::ProviderAttemptState::Dispatched
        }
    );
    if report_unknown {
        let first = controller.result().unwrap().unwrap_err() as *const _ as usize;
        let mut report = controller.unknown_report_controller();
        report.assert_unknown_retry_for_test(&writer).await;
        assert_eq!(
            controller.start().await.unwrap_err() as *const _ as usize,
            first
        );
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        assert_eq!(host.monotonic_deadline(), cut);
        assert_eq!(
            node.journal()
                .mailbox_local_hold(command)
                .await
                .unwrap()
                .unwrap(),
            hold
        );
    }
    assert!(matches!(
        controller.next_step_controller(),
        Err(MailboxHostError::StartupIncomplete)
    ));
    if retire {
        let first = controller.result().unwrap().unwrap_err() as *const _ as usize;
        super::terminal_cycle_custody::assert_retirement(
            &node,
            &host,
            &writer,
            case == ControllerCase::CommitCanceled,
        )
        .await;
        assert_eq!(
            controller.start().await.unwrap_err() as *const _ as usize,
            first
        );
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        assert_eq!(host.monotonic_deadline(), cut);
        assert_eq!(
            node.journal()
                .mailbox_local_hold(command)
                .await
                .unwrap()
                .unwrap(),
            hold
        );
    }
    assert!(!fixture.join("missing-startup.json").exists());
    writer.close().await;
    drop(controller);
    drop(node);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
