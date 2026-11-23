//! Actual shipped mailbox CLI; real enrollment/service, synthetic Native inputs.
use super::*;
use reasonbraid_node::Journal;
use std::io::Write;
use std::process::{Child, Command, ExitStatus};

fn mailbox_capsules(request: &Value) -> Vec<Value> {
    request["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|message| message["role"] == "user")
        .flat_map(|message| message["content"].as_array().unwrap())
        .filter(|content| content["type"] == "input_text")
        .filter_map(|content| serde_json::from_str::<Value>(content["text"].as_str().unwrap()).ok())
        .filter(|value| value["kind"] == "guest_mailbox")
        .collect()
}

struct ReportObservation {
    operation: Value,
    lease_epoch: i64,
    response: Value,
}

#[derive(Default)]
pub(super) struct ReportLoss {
    observations: Mutex<Vec<ReportObservation>>,
    failed_status: AtomicUsize,
    committed: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
impl ReportLoss {
    pub(super) async fn observe(
        &self,
        request: &Value,
        response: axum::response::Response,
    ) -> axum::response::Response {
        use axum::response::IntoResponse;
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, reasonbraid_node::MAX_MAILBOX_WIRE_METADATA_JSON_BYTES)
            .await
            .unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["result"]["kind"], "report_accepted");
        let first = {
            let mut observations = self.observations.lock().unwrap();
            assert!(
                observations.len() < 2,
                "only original report and one replay"
            );
            observations.push(ReportObservation {
                operation: request["operation"].clone(),
                lease_epoch: request["lease_epoch"].as_i64().unwrap(),
                response: value,
            });
            observations.len() == 1
        };
        if first {
            self.committed.notify_one();
            self.release.notified().await;
            let failed = (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                axum::Json(json!({"code":"synthetic_committed_report_response_lost"})),
            )
                .into_response();
            self.failed_status
                .store(usize::from(failed.status().as_u16()), Ordering::SeqCst);
            return failed;
        }
        axum::response::Response::from_parts(parts, Body::from(bytes))
    }
}

struct MailboxCli {
    child: Option<Child>,
    log: PathBuf,
}
impl MailboxCli {
    fn start(
        inputs: &NativeInputs,
        server: &TestServer,
        role: &str,
        token: Option<&Value>,
        log_name: &str,
    ) -> Self {
        let root = reasonbraid_core::repository_root().unwrap();
        // Explicitly build this shipped binary before the selected test. Cargo
        // does not provide CARGO_BIN_EXE_rb-node to another package's tests.
        let binary = root.join("target/release/rb-node");
        assert!(binary.is_file(), "build the current release rb-node first");
        let log = inputs.fixture.join(log_name);
        let output = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&log)
            .unwrap();
        let mut command = Command::new(binary);
        command
            .current_dir(root)
            .arg("--journal")
            .arg(inputs.fixture.join("node.db"))
            .args([
                "--server",
                &server.base_url(),
                "--node-id",
                role,
                "--host-claim",
                "synthetic-native-mailbox-cli",
                "--mailbox-worker-config",
                &relative(&inputs.fixture.join("worker.json")),
                "--fake-script",
                r#"[{"step":"complete"}]"#,
                "--poll-ms",
                "5",
                "--heartbeat-ms",
                "5",
                "--local-ceiling",
                r#"{"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1}"#,
            ])
            .stdout(output.try_clone().unwrap())
            .stderr(output);
        if let Some(token) = token {
            command.args([
                "--enroll-token",
                token["token_id"].as_str().unwrap(),
                "--enroll-nonce",
                token["nonce"].as_str().unwrap(),
            ]);
        }
        let child = command.spawn().unwrap();
        Self {
            child: Some(child),
            log,
        }
    }

    fn assert_running(&mut self) {
        let status = self.child.as_mut().unwrap().try_wait().unwrap();
        assert!(
            status.is_none(),
            "CLI exited before its known cycle: {status:?}\n{}",
            self.output()
        );
    }

    fn output(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap()
    }

    async fn wait(&mut self) -> ExitStatus {
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if let Some(status) = self.child.as_mut().unwrap().try_wait().unwrap() {
                    self.child.take(); // try_wait consumed the actual exit.
                    return status;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("bounded CLI owning teardown")
    }
}
impl Drop for MailboxCli {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // Failure fallback only. The passing control must consume its normal
            // fatal return above; killing the process proves no Native closure.
            if child.try_wait().ok().flatten().is_none() {
                if let Err(error) = child.kill() {
                    eprintln!("CLI fallback kill: {error}");
                }
            }
            loop {
                match child.wait() {
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(error) => eprintln!("CLI fallback reap: {error}"),
                    Ok(_) => (),
                }
                break;
            }
        }
    }
}

#[tokio::test]
#[ignore = "fresh release rb-node, explicit pinned Native mailbox artifacts/assets, owned PG and 8GiB admission"]
async fn shipped_mailbox_cli_enrolls_answers_retires_and_refuses_changed_settings() {
    known_cli_cycle(CliCase::Known).await;
}

#[tokio::test]
#[ignore = "fresh release rb-node, explicit pinned Native mailbox artifacts/assets, owned PG and 8GiB admission"]
async fn shipped_mailbox_cli_replays_committed_report_after_lost_response_once() {
    known_cli_cycle(CliCase::ReportLoss).await;
}

#[tokio::test]
#[ignore = "fresh release rb-node, explicit pinned Native mailbox artifacts/assets, owned PG and 8GiB admission; reproduces current restart limitation"]
async fn shipped_mailbox_cli_cannot_resume_active_identity_after_completed_cycle() {
    known_cli_cycle(CliCase::RestartRefusal).await;
}

#[derive(Clone, Copy)]
enum CliCase {
    Known,
    ReportLoss,
    RestartRefusal,
}

async fn known_cli_cycle(case: CliCase) {
    let lose_report = matches!(case, CliCase::ReportLoss);
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let gates = Arc::new(Mutex::new(Vec::new()));
    let server = ObservedServer::start(&pool, gates.clone()).await;
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"mailbox-cli-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let human = owner["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"mailbox-cli-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"mailbox-cli-recipient","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    grant_and_policy(&pool, &client, &server, tenant, human, role).await;
    let mut inputs = NativeInputs::start(&gates, tenant, role, sender, "positive");
    let loss = lose_report.then(|| Arc::new(ReportLoss::default()));
    *inputs.gate.report_observer.lock().unwrap() = loss.clone();
    let response = client
        .post(format!("{}/v1/nodes/enroll-tokens", server.base_url()))
        .header(PRINCIPAL_HEADER, human)
        .json(
            &json!({"tenant_id":tenant,"node_id":role,"host_claim":"synthetic-native-mailbox-cli"}),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let token: Value = response.json().await.unwrap();
    let response = client.post(format!("{}/v1/messages", server.base_url()))
        .header(PRINCIPAL_HEADER, sender)
        .json(&json!({"recipient_role":role,"kind":"question","body":INPUT,"idempotency_key":"native-cli-first-input"}))
        .send().await.unwrap();
    assert_eq!(response.status(), 201);
    let input = response.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let original_settings = std::fs::read(inputs.fixture.join("worker.json")).unwrap();
    let mut cli = MailboxCli::start(&inputs, &server, role, Some(&token), "mailbox-cli.log");
    tokio::time::timeout(Duration::from_secs(35), async {
        loop {
            tokio::select! {
                _ = inputs.gate.arrived.notified() => break,
                _ = tokio::time::sleep(Duration::from_millis(5)) => cli.assert_running(),
            }
        }
    })
    .await
    .expect("actual CLI source gate");
    assert_eq!(inputs.gate.observed.load(Ordering::SeqCst), 1);
    let requests: Vec<_> = std::fs::read_dir(&inputs.gate.provider)
        .unwrap()
        .map(|entry| entry.unwrap().path().join("request.json"))
        .filter(|path| path.is_file())
        .collect();
    assert_eq!(requests.len(), 1);
    let raw = std::fs::read(&requests[0]).unwrap();
    let request: Value = serde_json::from_slice(&raw).unwrap();
    let capsules = mailbox_capsules(&request);
    assert_eq!(capsules.len(), 1, "one actual mailbox envelope");
    let delivered = &capsules[0]["command"]["input"];
    assert_eq!(
        delivered["body"], INPUT,
        "complete original CRLF/UTF-8 body"
    );
    assert_eq!(delivered["message_id"], input);
    assert_eq!(delivered["tenant_id"], tenant);
    assert_eq!(delivered["sender_role"], sender);
    assert_eq!(delivered["recipient_role"], role);
    // The existing TLS fixture checks the complete actual request byte-for-byte.
    inputs.tls.arm(&raw).await;
    inputs.gate.release.notify_one();
    inputs.tls.arrived().await;
    inputs.tls.release();
    assert_eq!(inputs.tls.finish().await["state"]["responses_written"], 1);

    let journal = Journal::open_readonly(inputs.fixture.join("node.db"))
        .await
        .unwrap();
    let command: String = sqlx::query_scalar(
        "SELECT command_id FROM mailbox_commands WHERE tenant_id=$1 AND input_message_id=$2",
    )
    .bind(tenant)
    .bind(&input)
    .fetch_one(&pool)
    .await
    .unwrap();
    let command: MailboxCommandId = command.parse().unwrap();
    let before_loss = if let Some(loss) = &loss {
        tokio::time::timeout(Duration::from_secs(15), loss.committed.notified())
            .await
            .expect("real report committed before withheld response");
        cli.assert_running();
        let saved = journal.mailbox_report(command).await.unwrap().unwrap();
        assert!(journal
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .is_none());
        assert_eq!(
            journal
                .mailbox_controller_claim()
                .await
                .unwrap()
                .unwrap()
                .command_id,
            Some(command)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2"
            )
            .bind(tenant)
            .bind(saved.event_id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap(),
            1
        );
        {
            let observed = loss.observations.lock().unwrap();
            assert_eq!(observed.len(), 1);
            assert_eq!(
                observed[0].operation,
                serde_json::to_value(reasonbraid_node::MailboxWireOperation::Report {
                    event_id: saved.event_id,
                    report: saved.report.clone(),
                })
                .unwrap()
            );
            assert_eq!(observed[0].response["result"]["state"], "answered");
            assert_eq!(observed[0].response["result"]["replayed"], false);
        }
        let effects = conversation::effects(&pool, tenant).await;
        loss.release.notify_one();
        Some((saved, effects))
    } else {
        None
    };
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            cli.assert_running();
            if journal
                .mailbox_report_acceptance(command)
                .await
                .unwrap()
                .is_some()
                && journal.mailbox_controller_claim().await.unwrap().is_none()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("accepted original report and retired controller claim");
    let peer = || JournalPeer {
        journal: &journal,
        tenant: tenant.parse().unwrap(),
        role,
        sender,
    };
    let accepted = accepted_journal_answer(&pool, peer(), &input, &input, ANSWER).await;
    assert_eq!(accepted.saved.channel_version, 9);
    assert_ne!(accepted.reply, input);
    if let Some((saved, effects)) = &before_loss {
        assert_eq!(&accepted.saved, saved, "same first saved event/report/time");
        assert_eq!(conversation::effects(&pool, tenant).await, *effects);
        let observed = loss.as_ref().unwrap().observations.lock().unwrap();
        assert_eq!(observed.len(), 2);
        assert_eq!(observed[0].operation, observed[1].operation);
        assert!(observed[0].lease_epoch > 0);
        assert!(observed[1].lease_epoch > observed[0].lease_epoch);
        assert_eq!(observed[1].response["result"]["state"], "answered");
        assert_eq!(observed[1].response["result"]["replayed"], true);
        assert_eq!(
            observed[1].response["result"]["accepted_lease_epoch"],
            observed[0].lease_epoch
        );
        assert_eq!(
            observed[0].response["result"]["accepted_at"],
            observed[1].response["result"]["accepted_at"]
        );
    }

    // Deliberate source change only AFTER the real cycle's accepted retirement.
    // Valid JSON whitespace still changes the held bytes; it cannot be reloaded
    // or authorize another producer. No SIGINT/forced-kill success is inferred.
    let mut settings = std::fs::OpenOptions::new()
        .append(true)
        .open(inputs.fixture.join("worker.json"))
        .unwrap();
    settings.write_all(b"\n").unwrap();
    settings.sync_all().unwrap();
    drop(settings);
    let status = cli.wait().await;
    let output = cli.output();
    assert_eq!(status.code(), Some(1), "{output}");
    assert!(output.contains("reconciled with"), "{output}");
    assert!(
        output.contains("fatal worker error: worker mailbox error:"),
        "{output}"
    );
    assert!(
        output.contains("mailbox host original operator source did not verify"),
        "{output}"
    );
    assert!(!output.contains("panicked at"), "{output}");
    if lose_report {
        assert_eq!(
            loss.as_ref().unwrap().failed_status.load(Ordering::SeqCst),
            503
        );
        assert!(
            output.contains(
                "worker mailbox error: mailbox original report delivery did not complete"
            ),
            "{output}"
        );
        assert!(output.contains("— reconciling"), "{output}");
        assert!(
            output.lines().any(|line| line == "rb-node: reconciled"),
            "{output}"
        );
        println!("committed-report response-loss witness: actual first central answer committed while local acceptance absent/Claim retained; one503 drives same shipped CLI reconciliation, exact original report/event/time replay under newer signed lease, real replay acceptance/retirement; full domain effects unchanged and one Native provider/VM only");
    }
    assert!(journal.mailbox_controller_claim().await.unwrap().is_none());
    let after = accepted_journal_answer(&pool, peer(), &input, &input, ANSWER).await;
    assert_eq!(after.saved, accepted.saved);
    assert_eq!(after.reply, accepted.reply);
    assert_eq!(std::fs::read_dir(&inputs.gate.provider).unwrap().count(), 1);
    assert_eq!(
        std::fs::read_dir(inputs.fixture.join("runtime-attempts"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM node_events WHERE node_id=$1")
            .bind(role)
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM node_enroll_audit WHERE token_id=$1 AND decision='enrolled'"
        )
        .bind(token["token_id"].as_str().unwrap())
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    let facts: Value = sqlx::query_scalar("SELECT jsonb_build_object('provider',provider,'model',model,'harness',harness,'config',config) FROM incarnations WHERE node_id=$1")
        .bind(role).fetch_one(&pool).await.unwrap();
    assert_eq!(
        facts,
        json!({"provider":"synthetic-loopback","model":"reasonbraid-probe-model",
        "harness":"codex-0.160.0-serial-mailbox","config":{
            "mode":"mailbox_worker","profile":reasonbraid_node::GUEST_MAILBOX_PROFILE,
            "version":1,"transport":"synthetic-loopback-tls","lineage":"configured-only",
            "ordinary_work_adapter":"fake","ordinary_budget":"local-ceiling",
            "mailbox_budget":"protected-local-policy","max_calls":2,
            "call_limits":{"calls":1,"input_tokens":10,"output_tokens":2048,"wall_clock_seconds":30},
            "call_request_bytes":reasonbraid_node::MAX_MAILBOX_SOURCE_REQUEST_BYTES,
            "call_response_bytes":2097152}})
    );
    if matches!(case, CliCase::RestartRefusal) {
        // First process has returned through owning teardown. Restoring the
        // same operator DATA grants no execution; each new CLI still must pass
        // its actual selection, identity, channel and mailbox admission gates.
        std::fs::write(inputs.fixture.join("worker.json"), original_settings).unwrap();
        let cert = std::fs::read(inputs.fixture.join("cert.der")).unwrap();
        let key = std::fs::read(inputs.fixture.join("key.der")).unwrap();
        let effects = conversation::effects(&pool, tenant).await;
        let receipt = journal
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .unwrap();
        let mut existing = MailboxCli::start(&inputs, &server, role, None, "restart-no-token.log");
        assert_eq!(existing.wait().await.code(), Some(2));
        let refused = existing.output();
        assert!(
            refused.contains("required arguments were not provided"),
            "{refused}"
        );
        assert!(
            refused.contains("--enroll-token") && refused.contains("--enroll-nonce"),
            "{refused}"
        );
        let response = client.post(format!("{}/v1/nodes/enroll-tokens", server.base_url()))
            .header(PRINCIPAL_HEADER, human)
            .json(&json!({"tenant_id":tenant,"node_id":role,"host_claim":"synthetic-native-mailbox-cli"}))
            .send().await.unwrap();
        let status = response.status();
        let fresh: Value = response.json().await.unwrap();
        assert_eq!(
            status, 200,
            "actual fresh token after completed enrollment: {fresh}"
        );
        let mut replacement = MailboxCli::start(
            &inputs,
            &server,
            role,
            Some(&fresh),
            "restart-fresh-token.log",
        );
        assert_eq!(replacement.wait().await.code(), Some(1));
        let refused = replacement.output();
        assert!(
            refused.contains("enrollment failed")
                && refused.contains("the node is already enrolled"),
            "{refused}"
        );
        assert!(
            std::fs::read(inputs.fixture.join("cert.der")).unwrap() == cert,
            "original certificate unchanged"
        );
        assert!(
            std::fs::read(inputs.fixture.join("key.der")).unwrap() == key,
            "original key unchanged"
        );
        assert_eq!(conversation::effects(&pool, tenant).await, effects);
        assert_eq!(
            journal.mailbox_report(command).await.unwrap().unwrap(),
            accepted.saved
        );
        assert_eq!(
            journal
                .mailbox_report_acceptance(command)
                .await
                .unwrap()
                .unwrap(),
            receipt
        );
        assert!(journal.mailbox_controller_claim().await.unwrap().is_none());
        assert_eq!(std::fs::read_dir(&inputs.gate.provider).unwrap().count(), 1);
        assert_eq!(
            std::fs::read_dir(inputs.fixture.join("runtime-attempts"))
                .unwrap()
                .count(),
            1
        );
        let rows: Value = sqlx::query_scalar("SELECT jsonb_build_object('enrolled',(SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND decision='enrolled'),'refused',(SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND decision='refused'),'nodes',(SELECT count(*) FROM nodes WHERE node_id=$1),'certificates',(SELECT count(*) FROM node_certificates WHERE node_id=$1),'active_certificates',(SELECT count(*) FROM node_certificates WHERE node_id=$1 AND revoked_at IS NULL AND expires_at>clock_timestamp()),'incarnations',(SELECT count(*) FROM incarnations WHERE node_id=$1),'fresh_unused',(SELECT used_at IS NULL FROM node_enrollment_tokens WHERE token_id=$2))")
            .bind(role).bind(fresh["token_id"].as_str().unwrap()).fetch_one(&pool).await.unwrap();
        assert_eq!(
            rows,
            json!({"enrolled":1,"refused":1,"nodes":1,"certificates":1,"active_certificates":1,"incarnations":1,"fresh_unused":true})
        );
        println!("restart conflict reproduced: first shipped CLI known Native report accepted/retired/normal owning exit; unchanged protected selection and original identity cannot restart without required enrollment args (exit2), fresh real token issued200 but CLI enroll refuses active existing node (exit1); exact identity/report/receipt/domain effects unchanged, one provider/VM/enrollment/incarnation only. This is an open lifecycle defect, not successful restart qualification");
    }
    println!("shipped mailbox CLI witness: fresh actual HTTP enrollment/certificate/signed9, one original Native TLS request/known answer, accepted report and retired controller; exact role reply/ACK/local and central charge once, changed held settings fatal return through owning teardown, no second producer or ordinary adapter event. Synthetic authority/provider; no signal shutdown or real-agent/full qualification");
    drop(cli);
    drop(journal);
    drop(inputs);
    server.finish().await;
}
