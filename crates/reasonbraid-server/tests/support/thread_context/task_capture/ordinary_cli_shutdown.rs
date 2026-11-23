//! Ordinary CLI signals must drain the active borrowed tick.
use super::*;
use sha2::{Digest, Sha256};
use std::io::Write;

#[derive(Clone, Copy, Debug)]
enum Mode {
    Fake,
    Task,
    Mailbox,
}

impl Harness {
    async fn ordinary(&self, mode: Mode) -> Cli {
        self.ordinary_mode(mode, 4312, 4313).await
    }
    async fn ordinary_native_task(&self, control: u16, tls: u16) -> Cli {
        self.ordinary_mode(Mode::Task, control, tls).await
    }
    async fn ordinary_mode(&self, mode: Mode, control: u16, tls: u16) -> Cli {
        let output = file(&self.fixture.join("ordinary.log"));
        let root = reasonbraid_core::repository_root().unwrap();
        let mut command = tokio::process::Command::new(root.join("target/release/rb-node"));
        command
            .kill_on_drop(true)
            .arg("--journal")
            .arg(self.fixture.join("node.db"))
            .args([
                "--server",
                &self.server.base_url(),
                "--node-id",
                &self.role,
                "--host-claim",
                "context-native-cli",
                "--poll-ms",
                "5",
                "--heartbeat-ms",
                "20",
            ]);
        match mode {
            Mode::Fake => {
                command.args([
                    "--fake-script",
                    r#"[{"step":"emit_chunk","chunk":"original ordinary tick result"},{"step":"complete"}]"#,
                ]);
            }
            Mode::Task => {
                let path = self.settings(control, tls);
                let absolute = root.join(&path);
                let mut value: Value =
                    serde_json::from_slice(&std::fs::read(&absolute).unwrap()).unwrap();
                value["version"] = json!(1);
                std::fs::write(&absolute, serde_json::to_vec(&value).unwrap()).unwrap();
                command.args(["--guest-task-config", &path]);
            }
            Mode::Mailbox => {
                let path = self.fixture.join("mailbox.json");
                json_file(
                    &path,
                    &json!({"version":1,
                        "policy":relative(&self.fixture.join("unopened/policy.json")),
                        "startup_profile":relative(&self.fixture.join("unopened/startup.json")),
                        "max_calls":1,"call_maximum":{"calls":1,"input_tokens":2000,
                            "output_tokens":2000,"wall_clock_seconds":5,
                            "request_bytes":131072,"response_bytes":131072}}),
                );
                command.args([
                    "--mailbox-worker-config",
                    &relative(&path),
                    "--fake-script",
                    "[]",
                ]);
            }
        }
        let response = self
            .http
            .post(format!("{}/v1/nodes/enroll-tokens", self.server.base_url()))
            .header(
                PRINCIPAL_HEADER,
                self.owner["principal_id"].as_str().unwrap(),
            )
            .json(
                &json!({"tenant_id":self.owner["tenant_id"],"node_id":self.role,
                "host_claim":"context-native-cli"}),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let token: Value = response.json().await.unwrap();
        command.args([
            "--enroll-token",
            token["token_id"].as_str().unwrap(),
            "--enroll-nonce",
            token["nonce"].as_str().unwrap(),
        ]);
        Cli {
            child: command
                .stdout(output.try_clone().unwrap())
                .stderr(output)
                .spawn()
                .unwrap(),
            log: self.fixture.join("ordinary.log"),
        }
    }
}

#[tokio::test]
#[ignore = "shipped ordinary CLI INT/TERM through real enrollment; no work or Native producer"]
async fn ordinary_cli_idle_signals_drain_all_public_modes() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL required");
    let mut failures = Vec::new();
    for mode in [Mode::Fake, Mode::Task, Mode::Mailbox] {
        for signal in ["-INT", "-TERM"] {
            let harness = Harness::new(&pool).await;
            let mut cli = harness.ordinary(mode).await;
            cli.started("ordinary worker ready").await;
            let (status, text) = cli.stop(signal).await;
            harness.server.handle.abort();
            assert!(harness.server.handle.await.unwrap_err().is_cancelled());
            assert!(!harness.fixture.join("runtime-attempts").exists());
            assert!(!harness.fixture.join("unopened").exists());
            if status.code() != Some(0) {
                failures.push(format!("{mode:?}/{signal}: {status}: {text}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test]
#[ignore = "shipped ordinary CLI must drain held real poll/report responses; no Native producer"]
async fn ordinary_cli_signal_drains_original_tick_without_another_poll() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL required");
    for (report, signal) in [(false, "-INT"), (true, "-TERM")] {
        let harness = Harness::new(&pool).await;
        let gate = if report {
            &harness.state.ordinary_event
        } else {
            &harness.state.ordinary_poll
        };
        gate.hold.store(true, Ordering::SeqCst);
        let mut cli = harness.ordinary(Mode::Fake).await;
        cli.started("ordinary worker ready").await;
        let thread = if report {
            let thread = create(
                &harness.http,
                &harness.server,
                &harness.owner,
                "independent_panel",
            )
            .await;
            let path = format!("/v1/threads/{thread}/commands");
            command(
                &harness.http,
                &harness.server,
                harness.owner["principal_id"].as_str().unwrap(),
                &path,
                "thread.invite",
                json!({"tenant_id":harness.owner["tenant_id"],"agent_role":harness.role}),
            )
            .await;
            command(
                &harness.http,
                &harness.server,
                &harness.role,
                &path,
                "thread.accept_invitation",
                json!({"tenant_id":harness.owner["tenant_id"]}),
            )
            .await;
            Some(thread)
        } else {
            None
        };
        let arrived = tokio::time::timeout(Duration::from_secs(10), gate.arrived.notified())
            .await
            .is_ok();
        cli.signal(signal);
        cli.started("ordinary shutdown requested; draining current tick")
            .await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        let held = cli.child.try_wait().unwrap().is_none();
        let polls = harness.state.polls.load(Ordering::SeqCst);
        gate.release.notify_one();
        let (status, text) = cli.wait(signal).await;
        assert!(arrived && held && status.success(), "{text}");
        assert!(
            text.contains("ordinary shutdown complete; original worker drained"),
            "{text}"
        );
        assert_eq!(harness.state.polls.load(Ordering::SeqCst), polls);
        if let Some(thread) = thread {
            let events = harness.events(&thread).await;
            assert_eq!(
                events["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|event| event["body"]["content"] == "original ordinary tick result")
                    .count(),
                1
            );
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(harness.fixture.join("node.db"))
                    .read_only(true),
            )
            .await
            .unwrap();
            let completed: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM attempts WHERE status='completed'")
                    .fetch_one(&db)
                    .await
                    .unwrap();
            assert_eq!(completed, 1);
            db.close().await;
        }
        assert!(!harness.fixture.join("runtime-attempts").exists());
        harness.server.handle.abort();
        assert!(harness.server.handle.await.unwrap_err().is_cancelled());
    }
}

#[tokio::test]
#[ignore = "actual shipped legacy Task CLI INT/TERM during held Native TLS POST; qualified artifacts and owned PG required"]
async fn ordinary_task_cli_signals_drain_actual_native_provider_call() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL required");
    for signal in ["-INT", "-TERM"] {
        let harness = Harness::new(&pool).await;
        provider_files(&harness.fixture);
        let mut tls = Tls::start_mode(&harness.fixture, "held-armed");
        let ready = tls.read();
        assert_eq!(ready["phase"], "ready");
        let control = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        // ordinary() writes the same closed legacy settings. Give that writer
        // the actual reserved control/TLS ports instead of idle placeholders.
        let mut cli = harness
            .ordinary_native_task(
                control.local_addr().unwrap().port(),
                u16::try_from(ready["port"].as_u64().unwrap()).unwrap(),
            )
            .await;
        cli.started("ordinary worker ready").await;
        let thread = create(
            &harness.http,
            &harness.server,
            &harness.owner,
            "independent_panel",
        )
        .await;
        let path = format!("/v1/threads/{thread}/commands");
        command(
            &harness.http,
            &harness.server,
            harness.owner["principal_id"].as_str().unwrap(),
            &path,
            "thread.invite",
            json!({"tenant_id":harness.owner["tenant_id"],"agent_role":harness.role}),
        )
        .await;
        command(
            &harness.http,
            &harness.server,
            &harness.role,
            &path,
            "thread.accept_invitation",
            json!({"tenant_id":harness.owner["tenant_id"]}),
        )
        .await;
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(harness.fixture.join("node.db"))
                .read_only(true),
        )
        .await
        .unwrap();
        // Arm the short arrival bound only after the real guest has staged its
        // complete canonical request. Journal dispatch precedes this work.
        // Staging is timing DATA; the actual TLS arrival establishes flight.
        let staged = tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                let mut requests = Vec::new();
                for entry in std::fs::read_dir(harness.fixture.join("attempts")).unwrap() {
                    let entry = entry.unwrap();
                    if !entry.file_name().to_str().unwrap().starts_with("call-") {
                        continue;
                    }
                    if let Ok(bytes) = std::fs::read(entry.path().join("request.json")) {
                        if serde_json::from_slice::<Value>(&bytes).is_ok() {
                            requests.push(bytes);
                        }
                    }
                }
                if requests.len() == 1 {
                    break Some(requests.pop().unwrap());
                }
                if cli.child.try_wait().unwrap().is_some() {
                    break None;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await;
        let staged = match staged {
            Ok(Some(bytes)) => bytes,
            _ => {
                if cli.child.try_wait().unwrap().is_none() {
                    cli.signal(signal);
                }
                drop(tls); // EOF releases the actual fixture before CLI joining.
                let (status, text) = cli.wait(signal).await;
                panic!("original Task did not stage one complete request: {status}: {text}");
            }
        };
        tls.input.as_mut().unwrap().write_all(b"A").unwrap();
        tls.input.as_mut().unwrap().flush().unwrap();
        // Keep the real fixture owner in the blocking reader; the service and
        // CLI admission must continue on this test's asynchronous executor.
        let arrived = tokio::task::spawn_blocking(move || {
            let phase = tls.read();
            (tls, phase)
        })
        .await;
        let (mut tls, phase) = match arrived {
            Ok(value) => value,
            Err(error) => {
                if cli.child.try_wait().unwrap().is_none() {
                    cli.signal(signal);
                }
                let (status, text) = cli.wait(signal).await;
                panic!("TLS reader failed after actual fixture cleanup: {error}: {status}: {text}");
            }
        };
        if phase["phase"] != "post_arrived" {
            if cli.child.try_wait().unwrap().is_none() {
                cli.signal(signal);
            }
            drop(tls);
            let (status, text) = cli.wait(signal).await;
            panic!("TLS POST did not arrive: {phase}: {status}: {text}");
        }
        cli.signal(signal);
        cli.started("ordinary shutdown requested; draining current tick")
            .await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        let held = cli.child.try_wait().unwrap().is_none();
        let fixture = tokio::task::spawn_blocking(move || tls.finish()).await;
        let (status, text) = cli.wait(signal).await;
        assert!(held && status.success(), "{text}");
        let fixture = fixture.unwrap();
        assert_eq!(fixture["state"]["threads_consumed"], true);
        assert_eq!(fixture["state"]["response_hold_observed"], true);
        assert_eq!(fixture["state"]["response_hold_released"], true);
        assert_eq!(fixture["state"]["response_hold_timed_out"], false);
        assert_eq!(fixture["state"]["handler_errors"], 0);
        assert_eq!(fixture["state"]["requests"].as_array().unwrap().len(), 1);
        assert_eq!(
            fixture["state"]["requests"][0]["body_sha256"],
            format!("{:x}", Sha256::digest(&staged))
        );
        let request: Value = serde_json::from_slice(&staged).unwrap();
        assert_eq!(request["model"], "reasonbraid-probe-model");
        assert_eq!(request["max_output_tokens"], 2000);
        for table in ["attempts", "host_turn_finalizations", "host_budget_scopes"] {
            let count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
                .fetch_one(&db)
                .await
                .unwrap();
            assert_eq!(count, 1, "{table}");
        }
        let completed: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM attempts WHERE status='completed'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(completed, 1);
        db.close().await;
        let events = harness.events(&thread).await;
        assert_eq!(
            events["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|event| event["body"]["content"] == "reasonbraid synthetic startup response")
                .count(),
            1
        );
        assert_eq!(
            std::fs::read_dir(harness.fixture.join("runtime-attempts"))
                .unwrap()
                .count(),
            1
        );
        harness.server.handle.abort();
        assert!(harness.server.handle.await.unwrap_err().is_cancelled());
    }
}
