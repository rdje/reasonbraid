//! Native file preparation and explicit Execute publication/cleanup; no provider.
use super::*;
use sha2::Digest;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::Path;

fn private_json(path: &Path, data: &Value) {
    std::fs::write(path, serde_json::to_vec(data).unwrap()).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
}
fn relative(path: &Path) -> String {
    path.strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
#[ignore = "explicit protected publisher assets/mailbox artifact and installed QEMU; file preparation only"]
async fn original_mailbox_ready_uses_real_pinned_file_preparation_and_direct_cleanup() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit repository-relative mailbox artifact required");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for bad_provider in [false, true] {
        run_case(&assets, &artifacts, bad_provider, None).await;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExecutionCase {
    Publish,
    RevokeAfterCheck,
    CancelLocalWait,
}
#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; Execute may query/start VM before joined stop; current native revalidation pending"]
async fn original_mailbox_execution_publication_requires_current_original_and_joins() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::Publish,
        ExecutionCase::RevokeAfterCheck,
        ExecutionCase::CancelLocalWait,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

#[cfg(test)]
async fn run_case(
    assets: &str,
    artifacts: &str,
    bad_provider: bool,
    execution: Option<ExecutionCase>,
) {
    let fixture = reasonbraid_core::fixture::Fixture::create(
        "mailbox-native-ready",
        if bad_provider {
            "provider-refusal"
        } else {
            "prepared"
        },
    )
    .unwrap();
    std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let base = relative(fixture.path());
    for name in ["runtime-attempts", "provider-attempts", "credentials"] {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(fixture.join(name))
            .unwrap();
    }
    let profile_id = "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1";
    private_json(
        &fixture.join("runtime.json"),
        &json!({"version":1,"profile":profile_id,
        "assets":assets,"attempts":format!("{base}/runtime-attempts")}),
    );
    private_json(
        &fixture.join("provider.json"),
        &json!({"version":1,"profile":profile_id,
        "endpoint":"https://provider.example.invalid/v1/responses",
        "model":if bad_provider {"wrong-mailbox-model"} else {"reasonbraid-probe-model"},
        "credential":{"path":format!("{base}/credentials/unopened.key"),"version":"v1"},
        "attempts":format!("{base}/provider-attempts"),"tls":{"minimum":"1.3","trust":"system"}}),
    );
    std::fs::write(fixture.join("certificate.pem"), b"-----BEGIN CERTIFICATE-----\ncontrolled-file-preparation-data\n-----END CERTIFICATE-----\n").unwrap();
    std::fs::set_permissions(
        fixture.join("certificate.pem"),
        std::fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    let (tenant, role, sender, id, key, command) = (
        TenantId::new(),
        AgentRoleId::new(),
        AgentRoleId::new(),
        NodeId::new(),
        RequestId::new(),
        MailboxCommandId::new(),
    );
    let mut data = policy(tenant, role, sender);
    data["runtime_profile"] = json!(format!("{base}/runtime.json"));
    data["provider_profile"] = json!(format!("{base}/provider.json"));
    let policy_name = format!("{base}/policy.json");
    private_json(&fixture.join("policy.json"), &data);
    let issued = server_now() - TimeDelta::milliseconds(500);
    let expiry = server_now() + TimeDelta::minutes(10);
    let frame = json!({"channel_version":9,"result":{"kind":"original","request_id":key,"command":{
        "command_id":command,"input":{"tenant_id":tenant,"message_id":"native-ready","sender_role":sender,"recipient_role":role,
            "kind":"question","body":"actual original native mailbox file preparation","created_at":issued-TimeDelta::seconds(1),"expires_at":expiry},
        "root":{"root_message_id":"native-ready","input_depth":0,"limits":{"per_attempt":resources(),"per_root":resources(),
            "max_reply_depth":1,"max_concurrent":1,"issued_at":issued-TimeDelta::seconds(1),"expires_at":expiry}},
        "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources(),"issued_at":issued,"expires_at":expiry},
        "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}});
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&fixture.join("node.db"), &url, id).await;
    let reader = Journal::open_readonly(fixture.join("node.db"))
        .await
        .unwrap();
    let controller = reader.clone();
    let checks = Arc::new(AtomicUsize::new(0));
    let check_count = checks.clone();
    let policy_for_rpc = fixture.join("policy.json");
    let policy_data = data.clone();
    let foreign = if execution.is_some() {
        Some(open(&fixture.join("foreign.db"), &url, id).await)
    } else {
        None
    };
    let router = Router::new().route("/v1/nodes/mailbox",post(move |request: Request| {
        let frame = frame.clone(); let controller = controller.clone();
        let check_count=check_count.clone();let policy_for_rpc=policy_for_rpc.clone();let policy_data=policy_data.clone();
        async move {
            let bytes = to_bytes(request.into_body(),crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let request = MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token,TOKEN);
            assert_eq!(request.as_parts().lease_epoch,7);
            let value = match request.as_parts().operation {
                MailboxWireOperation::Claim{request_id} => { assert_eq!(request_id,key);
                    assert!(controller.mailbox_claim(request_id).await.unwrap().is_some()); frame },
                MailboxWireOperation::Receipt{command_id} => { assert_eq!(command_id,command);
                    assert!(controller.mailbox_command(command_id).await.unwrap().is_some());
                    json!({"channel_version":9,"result":{"kind":"received","command_id":command_id,
                        "exposed_at":issued,"received_at":server_now(),"replayed":false}}) },
                MailboxWireOperation::CheckStart{command_id} => { assert_eq!(command_id,command);
                    let index=check_count.fetch_add(1,Ordering::SeqCst);
                    assert_eq!(controller.mailbox_attempt(command).await.unwrap().unwrap().status,
                        if index==0 {ProviderAttemptState::Prepared} else {ProviderAttemptState::Dispatched});
                    assert!(index==0 || execution.is_some(),"fresh execution check is a separate post-marker request");
                    if index==1 && execution==Some(ExecutionCase::RevokeAfterCheck) {
                        let mut disabled=policy_data;disabled["enabled"]=json!(false);private_json(&policy_for_rpc,&disabled);
                    }
                    assert!(controller.mailbox_local_hold(command).await.unwrap().is_some());
                    json!({"channel_version":9,"result":{"kind":"start_checked","command_id":command_id,
                        "tenant_id":tenant,"recipient_role":role,"node_id":id,"lease_epoch":7,"checked_at":server_now(),
                        "handle_authorization_id":AuthorizationRecordId::new(),"send_authorization_id":AuthorizationRecordId::new()}}) },
                _ => panic!("unexpected native preparation operation"),
            };
            Json(value)
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let artifacts = artifacts.to_owned();
    let exercise = tokio::spawn(async move {
        let MailboxClaimProgress::Original { original, .. } = node
            .claim_mailbox_delivery(key, &policy_name)
            .await
            .unwrap()
        else {
            panic!("actual original required")
        };
        let prepared = node
            .prepare_mailbox_original(&original, &policy_name)
            .await
            .unwrap();
        let hold = prepared.local_hold().clone();
        let host = node
            .attach_mailbox_host(prepared, &policy_name)
            .await
            .unwrap();
        let expected = host.run().encoded_payload().to_vec();
        let intent = host.record_local_start_intent().await.unwrap();
        let startup_name = format!("{base}/startup.json");
        private_json(
            &fixture.join("startup.json"),
            &json!({"version":1,"profile":"darwin_arm64_serial_mailbox",
            "runtime_profile":format!("{base}/runtime.json"),"provider_profile":format!("{base}/provider.json"),
            "artifacts":artifacts,"certificate":format!("{base}/certificate.pem"),"host_control_port":4312,"fixture_port":4313,
            "startup_lifetime_ms":25000,"call_lifetime_ms":1000}),
        );
        let startup = intent.prepare_local_startup(&startup_name).await.unwrap();
        let cut = startup.monotonic_deadline();
        let writer = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(fixture.join("node.db")),
            )
            .await
            .unwrap();
        if !bad_provider {
            crate::node::mailbox::host::assert_native_operator_sources(&startup, &writer).await;
        }
        let sources = startup.prepare_source_files().await.unwrap();
        let environment = sources.prepare_environment().await.unwrap();
        let channel = environment.prepare_channel().await.unwrap();
        let launch = channel.prepare_launch().await.unwrap();
        let child = launch.start_child().await.unwrap();
        let clock = child.receive_startup_clock().await.unwrap();
        let input = clock.send_startup_input().await.unwrap();
        if bad_provider {
            crate::node::mailbox::host::assert_native_mailbox_ready_refusal(input).await;
            assert_eq!(
                std::fs::read_dir(fixture.join("runtime-attempts"))
                    .unwrap()
                    .count(),
                0
            );
        } else {
            let ready =
                crate::node::mailbox::host::assert_native_mailbox_ready(input, &writer).await;
            assert_eq!(ready.monotonic_deadline(), cut);
            let entries: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            assert_eq!(entries.len(), 1);
            let work = &entries[0];
            let owner: Value =
                serde_json::from_slice(&std::fs::read(work.join("owner.json")).unwrap()).unwrap();
            assert_eq!(owner["scope_id"], ready.data().scope_id());
            assert_eq!(owner["work"], relative(work));
            assert_eq!(
                owner["input_sha256"],
                format!("{:x}", sha2::Sha256::digest(&expected))
            );
            assert_eq!(
                std::fs::read(work.join("mailbox-input.json")).unwrap(),
                expected
            );
            let mut disabled = data.clone();
            disabled["enabled"] = json!(false);
            private_json(&fixture.join("policy.json"), &disabled);
            assert!(matches!(
                ready.check_local().await,
                Err(MailboxHostError::Budget(_))
            ));
            private_json(&fixture.join("policy.json"), &data);
            ready.check_local().await.unwrap();
            if let Some(case) = execution {
                let operator = startup.retained_operator_sources().unwrap();
                assert!(matches!(
                    foreign
                        .as_ref()
                        .unwrap()
                        .publish_mailbox_execution(&ready, &operator)
                        .await,
                    Err(MailboxHostError::ForeignOriginal)
                ));
                assert_eq!(
                    ready.local_execution_phase(),
                    crate::MailboxHostExecutionPhase::Unclaimed
                );
                match case {
                    ExecutionCase::CancelLocalWait => {
                        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
                        let mut pending =
                            Box::pin(node.publish_mailbox_execution(&ready, &operator));
                        assert!(
                            tokio::time::timeout(Duration::from_millis(10), &mut pending)
                                .await
                                .is_err()
                        );
                        assert_eq!(
                            ready.local_execution_phase(),
                            crate::MailboxHostExecutionPhase::Claimed
                        );
                        drop(pending);
                        block.rollback().await.unwrap();
                        assert!(ready.execution_server_check_data().is_none());
                        assert!(ready.retained_execution_publication().is_none());
                        assert!(matches!(
                            node.publish_mailbox_execution(&ready, &operator).await,
                            Err(MailboxHostError::ExecutionClaimed)
                        ));
                    }
                    ExecutionCase::RevokeAfterCheck => {
                        assert!(matches!(
                            node.publish_mailbox_execution(&ready, &operator).await,
                            Err(MailboxHostError::Budget(_))
                        ));
                        assert!(matches!(
                            ready.execution_server_check_data().unwrap().result(),
                            crate::MailboxWireMetadataResult::StartChecked { .. }
                        ));
                        assert!(ready.retained_execution_publication().is_none());
                        assert_eq!(
                            ready.local_execution_phase(),
                            crate::MailboxHostExecutionPhase::Claimed
                        );
                        private_json(&fixture.join("policy.json"), &data);
                    }
                    ExecutionCase::Publish => {
                        let (left, right) = tokio::join!(
                            node.publish_mailbox_execution(&ready, &operator),
                            node.publish_mailbox_execution(&ready, &operator)
                        );
                        assert_ne!(left.is_ok(), right.is_ok());
                        let (published, error) = if let Ok(published) = left {
                            (published, right.unwrap_err())
                        } else {
                            (right.unwrap(), left.unwrap_err())
                        };
                        assert!(matches!(error, MailboxHostError::ExecutionClaimed));
                        assert_eq!(
                            ready.local_execution_phase(),
                            crate::MailboxHostExecutionPhase::Published
                        );
                        assert_eq!(published.monotonic_deadline(), cut);
                        published.check_local().await.unwrap();
                        let alias = ready.retained_execution_publication().unwrap();
                        assert!(alias.is_same_execution_publication(&published));
                        drop(published);
                        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
                        let mut checking = Box::pin(alias.check_local());
                        assert!(
                            tokio::time::timeout(Duration::from_millis(10), &mut checking)
                                .await
                                .is_err()
                        );
                        drop(checking);
                        block.rollback().await.unwrap();
                        alias.check_local().await.unwrap();
                        crate::node::mailbox::host::assert_execution_data_agreement(
                            &alias, &expected,
                        )
                        .await;
                        node.channel().install_lease_for_test(
                            "controlled-execution-replacement-token".into(),
                            7,
                        );
                        assert!(matches!(
                            alias.check_local().await,
                            Err(MailboxHostError::Source(_))
                        ));
                        node.channel().install_lease_for_test(TOKEN.into(), 7);
                        assert!(ready
                            .retained_execution_publication()
                            .unwrap()
                            .is_same_execution_publication(&alias));
                    }
                }
                host.finish_local_startup_cleanup().await.unwrap();
                assert_eq!(
                    host.local_startup_cleanup_phase(),
                    crate::MailboxHostStartupCleanupPhase::Joined
                );
                crate::node::mailbox::host::assert_execution_native_exit(
                    &ready,
                    case == ExecutionCase::Publish,
                );
                assert_eq!(
                    checks.load(Ordering::SeqCst),
                    if case == ExecutionCase::CancelLocalWait {
                        1
                    } else {
                        2
                    }
                );
                println!("mailbox original execution-publication witness: actual Node/Ready/operator once claim, fresh post-marker central check/current local source gates, same-epoch pair fence, exact native frame/job/first cut/full hold; case={case:?}. Published Execute now reaches the fixed coordinator and may query/start VM before original joined stop/direct exit1; refusal/cancel sends no execution/direct exit0. Every native job/direct wait consumed; this control establishes no successful VM/SDK/source/provider/paid/accounting result from publication DATA");
            } else {
                crate::node::mailbox::host::assert_native_canceled_mailbox_call_read(ready, &host)
                    .await;
            }
        }
        assert_eq!(
            reader.mailbox_local_hold(command).await.unwrap().unwrap(),
            hold
        );
        assert_eq!(
            reader
                .mailbox_attempt(command)
                .await
                .unwrap()
                .unwrap()
                .status,
            ProviderAttemptState::Dispatched
        );
        assert_eq!(
            std::fs::read_dir(fixture.join("provider-attempts"))
                .unwrap()
                .count(),
            0
        );
        assert!(!fixture.join("credentials/unopened.key").exists());
        writer.close().await;
        println!("mailbox native preparation witness: actual protected publisher/mailbox image pins and installed executable handle, bad_provider={bad_provider}; original receive/hold/fixed child/clock/full input/Ready or actual EOF refusal and direct cleanup. Positive preparation checks exact original input/owner readback; refusal leaves no work. No credential open/provider attempt/accounting credit. Cases without Execute perform file preparation only; explicit Execute publication may query/start VM before stop and requires its own current native qualification");
    });
    let result = exercise.await;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    result.unwrap();
}
