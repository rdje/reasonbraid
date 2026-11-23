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

fn change_settings(inputs: &NativeInputs) {
    let mut settings = std::fs::OpenOptions::new()
        .append(true)
        .open(inputs.fixture.join("worker.json"))
        .unwrap();
    settings.write_all(b"\n").unwrap();
    settings.sync_all().unwrap();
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

#[derive(Default)]
pub(super) struct StartupGate {
    arrived: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
impl StartupGate {
    pub(super) async fn observe(
        &self,
        response: axum::response::Response,
    ) -> axum::response::Response {
        assert_eq!(response.status(), 200);
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, 2048).await.unwrap();
        let data: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(data["matched"], true);
        assert_eq!(data["channel_version"], 9);
        self.arrived.notify_one();
        self.release.notified().await;
        axum::response::Response::from_parts(parts, Body::from(bytes))
    }
}

#[derive(Default)]
pub(super) struct EmptyObserver {
    receipt: Mutex<Option<(Value, Value)>>,
    arrived: tokio::sync::Notify,
}
impl EmptyObserver {
    pub(super) async fn observe(
        &self,
        request: &Value,
        response: axum::response::Response,
    ) -> axum::response::Response {
        assert_eq!(response.status(), 200);
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, reasonbraid_node::MAX_MAILBOX_WIRE_METADATA_JSON_BYTES)
            .await
            .unwrap();
        let data: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(data["channel_version"], 9);
        assert_eq!(data["result"]["kind"], "empty");
        let mut receipt = self.receipt.lock().unwrap();
        if receipt.is_none() {
            *receipt = Some((request.clone(), data));
            self.arrived.notify_one();
        }
        axum::response::Response::from_parts(parts, Body::from(bytes))
    }
}
impl MailboxCli {
    fn start(
        inputs: &NativeInputs,
        server: &TestServer,
        role: &str,
        token: Option<&Value>,
        log_name: &str,
    ) -> Self {
        Self::start_mode(inputs, server, role, token, log_name, false)
    }

    fn resume(inputs: &NativeInputs, server: &TestServer, role: &str, log_name: &str) -> Self {
        Self::start_mode(inputs, server, role, None, log_name, true)
    }

    fn start_mode(
        inputs: &NativeInputs,
        server: &TestServer,
        role: &str,
        token: Option<&Value>,
        log_name: &str,
        resume: bool,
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
                if resume {
                    "--resume-mailbox"
                } else {
                    "--mailbox-worker-config"
                },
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

    fn signal(&mut self, signal: &str) {
        self.assert_running();
        let pid = self.child.as_ref().unwrap().id().to_string();
        assert!(Command::new("/bin/kill")
            .args([signal, &pid])
            .status()
            .unwrap()
            .success());
    }

    async fn stopping(&mut self) {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if self
                    .output()
                    .contains("ordinary shutdown requested; draining current tick")
                {
                    break;
                }
                self.assert_running();
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("actual ordinary stop request");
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
#[ignore = "fresh release rb-node, explicit pinned Native mailbox artifacts/assets, owned PG and 8GiB admission; old fresh-enrollment forms still refuse active identity"]
async fn shipped_mailbox_cli_fresh_enrollment_forms_refuse_existing_identity_after_completed_cycle()
{
    known_cli_cycle(CliCase::RestartRefusal).await;
}

#[tokio::test]
#[ignore = "fresh release rb-node, explicit pinned Native mailbox artifacts/assets, owned PG and 8GiB admission"]
async fn shipped_mailbox_cli_resumes_existing_identity_and_records_empty_without_repeating_work() {
    known_cli_cycle(CliCase::Resume).await;
}

#[tokio::test]
#[ignore = "actual shipped mailbox CLI INT/TERM during held Native TLS POST; qualified artifacts and owned PG required"]
async fn shipped_mailbox_cli_signals_drain_actual_native_provider_call() {
    assert!(pool().await.is_some(), "owned PostgreSQL required");
    for signal in ["-INT", "-TERM"] {
        known_cli_cycle(CliCase::Signal(signal)).await;
    }
}

#[derive(Clone, Copy)]
enum CliCase {
    Known,
    ReportLoss,
    RestartRefusal,
    Resume,
    Signal(&'static str),
}

async fn known_cli_cycle(case: CliCase) {
    let lose_report = matches!(case, CliCase::ReportLoss);
    let signal = match case {
        CliCase::Signal(signal) => Some(signal),
        _ => None,
    };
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
    if let Some(signal) = signal {
        cli.signal(signal);
        cli.stopping().await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        cli.assert_running(); // Real provider response is still held.
    }
    inputs.tls.release();
    assert_eq!(inputs.tls.finish().await["state"]["responses_written"], 1);
    let stopped = if signal.is_some() {
        Some(cli.wait().await)
    } else {
        None
    };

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
            if stopped.is_none() {
                cli.assert_running();
            }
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

    // Ordinary source-refusal controls keep their original fatal cause. Signal
    // cases instead consume the already drained CLI and never change settings.
    let status = if let Some(status) = stopped {
        status
    } else {
        change_settings(&inputs);
        cli.wait().await
    };
    let output = cli.output();
    assert!(output.contains("reconciled with"), "{output}");
    if signal.is_some() {
        assert_eq!(status.code(), Some(0), "{output}");
        assert!(
            output.contains("ordinary shutdown complete; original worker drained"),
            "{output}"
        );
    } else {
        assert_eq!(status.code(), Some(1), "{output}");
        assert!(
            output.contains("fatal worker error: worker mailbox error:"),
            "{output}"
        );
        assert!(
            output.contains("mailbox host original operator source did not verify"),
            "{output}"
        );
    }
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
    if matches!(case, CliCase::Resume) {
        let path = inputs.fixture.join("worker.json");
        let cert = std::fs::read(inputs.fixture.join("cert.der")).unwrap();
        let key = std::fs::read(inputs.fixture.join("key.der")).unwrap();
        let effects = conversation::effects(&pool, tenant).await;
        let receipt = journal
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .unwrap();
        let original_epoch: i64 =
            sqlx::query_scalar("SELECT lease_epoch FROM node_leases WHERE node_id=$1")
                .bind(role)
                .fetch_one(&pool)
                .await
                .unwrap();

        let mut mismatch: Value = serde_json::from_slice(&original_settings).unwrap();
        mismatch["max_calls"] = json!(1);
        std::fs::write(&path, serde_json::to_vec(&mismatch).unwrap()).unwrap();
        let mut refused = MailboxCli::resume(&inputs, &server, role, "resume-mismatch.log");
        assert_eq!(refused.wait().await.code(), Some(1));
        assert!(
            refused
                .output()
                .contains("startup declaration differs from enrollment"),
            "{}",
            refused.output()
        );

        std::fs::write(&path, &original_settings).unwrap();
        let startup = Arc::new(StartupGate::default());
        *inputs.gate.startup_observer.lock().unwrap() = Some(startup.clone());
        let mut changed = MailboxCli::resume(&inputs, &server, role, "resume-source-changed.log");
        tokio::time::timeout(Duration::from_secs(10), startup.arrived.notified())
            .await
            .expect("actual matched declaration response before source change");
        changed.assert_running();
        change_settings(&inputs);
        startup.release.notify_one();
        assert_eq!(changed.wait().await.code(), Some(1));
        assert!(
            changed.output().contains("mailbox startup source changed"),
            "{}",
            changed.output()
        );
        *inputs.gate.startup_observer.lock().unwrap() = None;
        assert_eq!(conversation::effects(&pool, tenant).await, effects);
        assert!(journal.mailbox_controller_claim().await.unwrap().is_none());

        std::fs::write(&path, &original_settings).unwrap();
        let empty = Arc::new(EmptyObserver::default());
        *inputs.gate.empty_observer.lock().unwrap() = Some(empty.clone());
        let mut resumed = MailboxCli::resume(&inputs, &server, role, "resume-existing.log");
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                tokio::select! {
                    _ = empty.arrived.notified() => break,
                    _ = tokio::time::sleep(Duration::from_millis(5)) => resumed.assert_running(),
                }
            }
        })
        .await
        .expect("actual resumed signed9 Empty response");
        let (request, response) = empty.receipt.lock().unwrap().clone().unwrap();
        assert_eq!(request["node_id"], role);
        assert_eq!(request["channel_version"], 9);
        let epoch = request["lease_epoch"].as_i64().unwrap();
        assert!(epoch > original_epoch);
        assert_eq!(
            response["result"]["request_id"],
            request["operation"]["request_id"]
        );
        let request_id = response["result"]["request_id"].as_str().unwrap();
        let reader = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(inputs.fixture.join("node.db"))
                    .read_only(true)
                    .busy_timeout(Duration::from_secs(5)),
            )
            .await
            .unwrap();
        let stored: (String, String) = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                resumed.assert_running();
                let row = sqlx::query_as("SELECT empty_authorization_id,empty_decided_at FROM mailbox_controller_claims WHERE request_id=? AND empty_recorded_at IS NOT NULL")
                    .bind(request_id).fetch_optional(&reader).await.unwrap();
                if let Some(row) = row { break row; }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }).await.expect("actual client saved the exact Empty decision");
        reader.close().await;
        assert_eq!(
            stored.0,
            response["result"]["authorization_id"].as_str().unwrap()
        );
        let decided: chrono::DateTime<Utc> = stored.1.parse().unwrap();
        let actual: chrono::DateTime<Utc> = response["result"]["decided_at"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(decided, actual);
        let claim = journal
            .mailbox_claim(request_id.parse().unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(claim.context.lease_epoch, epoch);
        assert!(claim.command_id.is_none());

        // Finish only after real response consumption/SQLite persistence. The
        // existing fatal-source path owns teardown; no signal success is inferred.
        change_settings(&inputs);
        assert_eq!(resumed.wait().await.code(), Some(1));
        let output = resumed.output();
        assert!(
            output.contains("existing mailbox startup declaration matched"),
            "{output}"
        );
        assert!(
            output.contains("fatal worker error: worker mailbox error:"),
            "{output}"
        );
        assert!(!output.contains("enrolled on host claim"), "{output}");
        assert!(!output.contains("panicked at"), "{output}");
        assert_eq!(
            std::fs::read(inputs.fixture.join("cert.der")).unwrap(),
            cert
        );
        assert_eq!(std::fs::read(inputs.fixture.join("key.der")).unwrap(), key);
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
        assert_eq!(std::fs::read_dir(&inputs.gate.provider).unwrap().count(), 1);
        assert_eq!(
            std::fs::read_dir(inputs.fixture.join("runtime-attempts"))
                .unwrap()
                .count(),
            1
        );
        let counts: (i64, i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND decision='enrolled'), (SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND decision='refused'), (SELECT count(*) FROM node_certificates WHERE node_id=$1), (SELECT count(*) FROM incarnations WHERE node_id=$1)")
            .bind(role).fetch_one(&pool).await.unwrap();
        assert_eq!(counts, (1, 0, 1, 1));
        println!("actual mailbox resume: original Native answer accepted/retired/owning exit; existing identity rejects declaration mismatch and held-source change after real matched response; unchanged selection then resumes without token, newer signed9 lease and exact real Empty persisted by client; original identity/report/acceptance/domain effects and one VM/provider/enrollment/incarnation unchanged");
    }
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
        println!("old fresh-enrollment forms remain refused: first shipped CLI known Native report accepted/retired/normal owning exit; old form without required enrollment args exits2, fresh real token200 still cannot replace active identity (exit1). Exact identity/report/receipt/domain effects and one provider/VM/enrollment/incarnation unchanged. Explicit resume is qualified by its separate control");
    }
    if let Some(signal) = signal {
        println!("shipped mailbox CLI signal witness: {signal} while original Native TLS POST is held; process retained until release, exit0 through owning teardown, original answer/report/retirement and local/central charge once, one VM/provider and no ordinary adapter event. Synthetic authority/provider; no exhaustive interruption or real-agent/full qualification");
    } else {
        println!("shipped mailbox CLI witness: fresh actual HTTP enrollment/certificate/signed9, one original Native TLS request/known answer, accepted report and retired controller; exact role reply/ACK/local and central charge once, changed held settings fatal return through owning teardown, no second producer or ordinary adapter event. Synthetic authority/provider; no signal shutdown or real-agent/full qualification");
    }
    drop(cli);
    drop(journal);
    drop(inputs);
    server.finish().await;
}
