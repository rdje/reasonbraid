//! Real binary / owned HTTP-origin controls, not server authority qualification.

use axum::{
    body::Bytes,
    extract::{OriginalUri, Path, Query, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use reasonbraid_cli::{StateFile, StoredPrincipal};
use reasonbraid_core::{AgentRoleId, EventId, HumanPrincipalId, TenantId};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::PathBuf, process::Stdio, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Mutex,
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let cwd = std::env::current_dir().unwrap();
        let root = cwd
            .ancestors()
            .find(|p| p.join("crates/reasonbraid-cli/Cargo.toml").is_file())
            .expect("run inside repository");
        let path = root
            .join("target/cli-mailbox-controls")
            .join(uuid::Uuid::now_v7().to_string());
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn path_with_git_only(&self) -> &std::path::Path {
        let executable_path = std::env::var_os("PATH").unwrap_or_default();
        let git = std::env::split_paths(&executable_path)
            .map(|dir| dir.join("git"))
            .find(|path| path.is_file())
            .expect("Git is required for mailbox workspace verification");
        let git = std::fs::canonicalize(git).unwrap();
        std::os::unix::fs::symlink(git, self.0.join("git")).unwrap();
        &self.0
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }
}

async fn rb(fixture: &Fixture, base: &str, args: &[&str]) -> (bool, String, String) {
    rb_with_input(fixture, Some(base), args, None).await
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
async fn assert_expected_native_pairing(
    fixture: &Fixture,
    alias: &str,
    harness: &str,
    session: &str,
) {
    let other = uuid::Uuid::now_v7().to_string();
    for (expected, state) in [(session, "matching"), (other.as_str(), "mismatched")] {
        let native_session = format!("{harness}:{expected}");
        let (ok, out, err) = rb_with_input(
            fixture,
            None,
            &[
                "mailbox",
                "listener",
                "health",
                "--as",
                alias,
                "--expect-native-session",
                &native_session,
            ],
            None,
        )
        .await;
        assert!(ok && !out.contains(expected), "{out}: {err}");
        let health: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            health["native_pairing"],
            json!({"harness":harness, "state":state})
        );
    }

    use sha2::{Digest, Sha256};
    let (ok, out, err) = rb_with_input(
        fixture,
        None,
        &[
            "mailbox",
            "listener",
            "health",
            "--as",
            alias,
            "--expect-enrolled-session",
        ],
        None,
    )
    .await;
    assert!(ok && !out.contains(session), "{out}: {err}");
    let health: Value = serde_json::from_str(&out).unwrap();
    let digest = format!("{:x}", Sha256::digest(format!("{harness}:{session}")));
    assert_eq!(
        health["enrollment_expectation"],
        json!({"state": "verified", "session_digest": digest})
    );
    assert_eq!(
        health["native_pairing"],
        json!({"harness": harness, "state": "matching"})
    );

    let replaced_session = "0".repeat(64);
    let (ok, out, err) = rb_with_input(
        fixture,
        None,
        &[
            "mailbox",
            "listener",
            "health",
            "--as",
            alias,
            "--expect-enrolled-session",
            "--checkpoint-revision",
            "0000000000000000000000000000000000000000",
            "--checkpoint-resume",
            "MEMORY.md",
            "--checkpoint-session-digest",
            &replaced_session,
        ],
        None,
    )
    .await;
    assert!(
        !ok && out.is_empty() && err.contains("session in the handoff report"),
        "{out}: {err}"
    );
}

async fn rb_with_input(
    fixture: &Fixture,
    base: Option<&str>,
    args: &[&str],
    input: Option<&str>,
) -> (bool, String, String) {
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
    match base {
        Some(base) => command.env("REASONBRAID_SERVER", base),
        None => command.env_remove("REASONBRAID_SERVER"),
    };
    command.env("REASONBRAID_CLI_STATE", fixture.0.join("state"));
    run_rb(command, args, input).await
}

async fn run_rb(
    mut command: tokio::process::Command,
    args: &[&str],
    input: Option<&str>,
) -> (bool, String, String) {
    let mut child = command
        .args(args)
        .env("NO_PROXY", "127.0.0.1,localhost")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    if let Some(input) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .await
            .unwrap();
    }
    let mut stdout = child.stdout.take().unwrap().take(1_048_577);
    let mut stderr = child.stderr.take().unwrap().take(1_048_577);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let observed = tokio::time::timeout(Duration::from_secs(90), async {
        tokio::try_join!(
            stdout.read_to_end(&mut out),
            stderr.read_to_end(&mut err),
            child.wait()
        )
    })
    .await;
    let status = match observed {
        Ok(Ok((_, _, status))) => status,
        failure => {
            let _ = child.start_kill();
            let _ = child.wait().await;
            panic!("owned rb failed to finish: {failure:?}");
        }
    };
    assert!(out.len() <= 1_048_576 && err.len() <= 1_048_576);
    (
        status.success(),
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[cfg(unix)]
#[tokio::test]
async fn paired_codex_session_state_uses_only_exact_metadata() {
    use async_tungstenite::{tokio::accept_async, tungstenite::Message};
    use futures_util::StreamExt;
    use tokio::net::{TcpListener, UnixListener};

    let fixture = Fixture::new();
    let socket_dir = Fixture(
        fixture
            .0
            .ancestors()
            .nth(2)
            .unwrap()
            .join(format!("rs-{}", uuid::Uuid::now_v7().simple())),
    );
    std::fs::create_dir(&socket_dir.0).unwrap();
    let socket_path = socket_dir.0.join("s");
    let observer = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let peer = AgentRoleId::new();
    let thread = uuid::Uuid::now_v7().to_string();
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    state.principals.insert(
        "observer".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: observer.clone(),
            tenant: tenant.clone(),
            server: None,
        },
    );
    let state_dir = fixture.0.join("state");
    state.save(&state_dir).unwrap();
    let before = std::fs::read(state_dir.join("state.json")).unwrap();
    let verified_identity = json!({
        "name": "self-enrolled", "principal_id": observer, "tenant_id": tenant,
    });
    let identity = Arc::new(Mutex::new(verified_identity.clone()));
    let identity_reply = identity.clone();
    let identity_observer = observer.clone();
    let peer_observer = observer.clone();
    let resolved = peer.to_string();
    let router = Router::new()
        .route(
            "/v1/messages/identity",
            get(move |headers: HeaderMap| {
                let observer = identity_observer.clone();
                let reply = identity_reply.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], observer);
                    Json(reply.lock().await.clone())
                }
            }),
        )
        .route(
            "/v1/directory/mailbox-peers/resolve",
            get(
                move |headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                    let observer = peer_observer.clone();
                    let resolved = resolved.clone();
                    async move {
                        assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], observer);
                        assert_eq!(query["name"], "opted-in-peer");
                        Json(json!({"role_id": resolved}))
                    }
                },
            ),
        );
    let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", http.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(http, router).await.unwrap() });
    let args = ["mailbox", "session-state", "opted-in-peer", "--json"];
    let self_args = [
        "mailbox",
        "session-state",
        "self-enrolled",
        "--as",
        "observer",
        "--json",
    ];
    let pairing = json!({
        "role_id": peer,
        "thread_id": thread,
        "workspace": fixture.0,
        "socket": socket_path,
    });
    let input = pairing.to_string();
    let mut own_pairing = pairing.clone();
    own_pairing["role_id"] = json!(observer);
    let own_input = own_pairing.to_string();
    let (ok, out, err) = rb_with_input(&fixture, Some(&base), &args, Some(&input)).await;
    assert!(ok, "{err}");
    let observation: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(observation["state"], "unknown");
    assert_eq!(observation["reason"], "connection");

    let listener = UnixListener::bind(&socket_path).unwrap();
    let mut wrong_role = pairing.clone();
    wrong_role["role_id"] = json!(AgentRoleId::new());
    let (ok, out, err) =
        rb_with_input(&fixture, Some(&base), &args, Some(&wrong_role.to_string())).await;
    assert!(!ok && out.is_empty() && err.contains("differs from the authorized pairing"));
    for (field, wrong_value) in [
        ("name", json!("observer")),
        ("principal_id", json!(AgentRoleId::new())),
        ("tenant_id", json!(TenantId::new())),
    ] {
        let mut unverified = verified_identity.clone();
        unverified[field] = wrong_value;
        *identity.lock().await = unverified;
        let (ok, out, err) =
            rb_with_input(&fixture, Some(&base), &self_args, Some(&own_input)).await;
        assert!(!ok && out.is_empty() && err.contains("differs from the authorized pairing"));
    }
    *identity.lock().await = verified_identity;

    let statuses = [
        (json!({"type":"idle"}), "idle", Value::Null),
        (
            json!({"type":"active","activeFlags":[]}),
            "running",
            Value::Null,
        ),
        (
            json!({"type":"active","activeFlags":["waitingOnApproval","waitingOnUserInput"]}),
            "waiting",
            json!(["approval", "user_input"]),
        ),
        (json!({"type":"notLoaded"}), "unknown", json!("saved_only")),
        (
            json!({"type":"active","activeFlags":["futureFlag"]}),
            "unknown",
            json!("unsupported_status"),
        ),
    ];
    let idle_metadata = json!({
        "id":thread,"cwd":fixture.0,"status":{"type":"idle"},"preview":"private excerpt"
    });
    let mut cases: Vec<_> = statuses
        .into_iter()
        .map(|(status, expected, detail)| {
            let mut metadata = idle_metadata.clone();
            metadata["status"] = status;
            (metadata, expected, detail, false)
        })
        .collect();
    cases.push((idle_metadata.clone(), "idle", Value::Null, true));
    for (field, wrong_value) in [
        ("id", json!(uuid::Uuid::now_v7().to_string())),
        ("cwd", json!(socket_dir.0)),
    ] {
        let mut wrong_metadata = idle_metadata.clone();
        wrong_metadata[field] = wrong_value;
        cases.push((wrong_metadata, "unknown", json!("pairing_mismatch"), false));
    }
    for (metadata, expected, detail, own_session) in cases {
        let reply = json!({"id":2,"result":{"thread":metadata}});
        let (command, pairing_input) = if own_session {
            (&self_args[..], &own_input)
        } else {
            (&args[..], &input)
        };
        let client = rb_with_input(&fixture, Some(&base), command, Some(pairing_input));
        let observe_traffic = async {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = accept_async(stream).await.unwrap();
            let initialize: Value =
                serde_json::from_str(socket.next().await.unwrap().unwrap().to_text().unwrap())
                    .unwrap();
            assert_eq!(initialize["method"], "initialize");
            socket
                .send(Message::text(r#"{"id":1,"result":{}}"#))
                .await
                .unwrap();
            let initialized = socket.next().await.unwrap().unwrap();
            assert_eq!(
                initialized.to_text().unwrap(),
                r#"{"method":"initialized"}"#
            );
            let request: Value =
                serde_json::from_str(socket.next().await.unwrap().unwrap().to_text().unwrap())
                    .unwrap();
            assert_eq!(
                request,
                json!({"id":2,"method":"thread/read","params":{
                    "threadId":thread,"includeTurns":false
                }})
            );
            socket.send(Message::text(reply.to_string())).await.unwrap();
            assert!(!matches!(socket.next().await, Some(Ok(Message::Text(_)))));
        };
        let ((ok, out, err), ()) = tokio::time::timeout(Duration::from_secs(12), async {
            tokio::join!(client, observe_traffic)
        })
        .await
        .unwrap();
        assert!(ok, "{err}");
        let observation: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(observation["harness"], "codex");
        let observed_at = observation["observed_at"].as_str().unwrap();
        assert!(time::UtcDateTime::parse(
            observed_at,
            &time::format_description::well_known::Rfc3339
        )
        .is_ok());
        assert!(observed_at.len() == 24 && observed_at.ends_with('Z'));
        assert_eq!(observation["state"], expected);
        assert_eq!(
            observation[if expected == "waiting" {
                "waiting_for"
            } else {
                "reason"
            }],
            detail
        );
        assert!(
            !out.contains(&peer.to_string())
                && !out.contains(&observer)
                && !out.contains(&thread)
                && !out.contains("private excerpt")
        );
    }
    assert_eq!(std::fs::read(state_dir.join("state.json")).unwrap(), before);
    server.abort();
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn dsh_refusal_delivery_recovers_exact_operator_receipt() {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

    let fixture = Fixture::new();
    let state_dir = fixture.0.join("state");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let sender = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let operator = AgentRoleId::new();
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "worker".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: sender.clone(),
            tenant: tenant.clone(),
            server: Some(base.clone()),
        },
    );
    state.save(&state_dir).unwrap();
    let binding = format!("{:x}", Sha256::digest(json!([base, sender]).to_string()));
    let mailbox = state_dir.join("listeners").join(binding);
    let retained = mailbox.join("dsh-native-interruption");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&retained)
        .unwrap();
    std::fs::OpenOptions::new()
        .mode(0o600)
        .write(true)
        .create_new(true)
        .open(retained.join("state.json"))
        .unwrap()
        .write_all(
            json!({
                "event":{"session":"private-session","turn":23,"outcome":"content_refused"},
                "observed_at":"2026-12-12T12:00:00Z",
            })
            .to_string()
            .as_bytes(),
        )
        .unwrap();

    let deliveries = Arc::new(Mutex::new(Vec::<Value>::new()));
    let origin = Router::new()
        .route("/v1/messages/identity", get({
            let sender = sender.clone();
            move |headers: HeaderMap| {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], sender);
                let identity = json!({"principal_id":sender,"tenant_id":tenant,"name":"worker"});
                async move { Json(identity) }
            }
        }))
        .route("/v1/directory/mailbox-peers/resolve", get({
            let sender = sender.clone();
            move |headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], sender);
                async move {
                    if query["name"] == "duty-operator" {
                        (StatusCode::OK, Json(json!({"role_id":operator})))
                    } else {
                        (StatusCode::NOT_FOUND, Json(json!({
                            "code":"not_found","message":"No addressable peer with that name.",
                        })))
                    }
                }
            }
        }))
        .route("/v1/messages", post({
            let deliveries = deliveries.clone();
            let sender = sender.clone();
            move |headers: HeaderMap, Json(request): Json<Value>| {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], sender);
                let deliveries = deliveries.clone();
                let sender = sender.clone();
                async move {
                    assert_eq!(request["recipient_role"], json!(operator));
                    assert_eq!(request["kind"], "other");
                    let mut deliveries = deliveries.lock().await;
                    let Some(original) = deliveries.iter().position(|entry| {
                        entry["idempotency_key"] == request["idempotency_key"]
                    }) else {
                        deliveries.push(request);
                        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({
                            "code":"temporarily_unavailable","message":"lost receipt",
                        })));
                    };
                    assert_eq!(request, deliveries[original]);
                    deliveries.push(request);
                    let message_id = if original == 0 { "msg_dsh_refusal_once" } else { "msg_dsh_automatic" };
                    (StatusCode::OK, Json(json!({
                        "message_id":message_id,"sender_id":sender,
                        "recipient_role":operator,"kind":"other","reply_to":null,"replayed":true,
                    })))
                }
            }
        }));
    let server = tokio::spawn(async move { axum::serve(listener, origin).await.unwrap() });

    let list_args = ["mailbox", "listener", "dsh-refusals", "--as", "worker"];
    let (ok, listed, err) = rb(&fixture, &base, &list_args).await;
    assert!(ok, "{err}");
    let report: Value = serde_json::from_str(&listed).unwrap();
    let alert = report["alerts"][0]["alert_id"].as_str().unwrap();
    let approve = async |destination: &str, harness: &str| {
        rb(
            &fixture,
            &base,
            &[
                "mailbox",
                "listener",
                "policy-operator",
                destination,
                "--harness",
                harness,
                "--as",
                "worker",
            ],
        )
        .await
    };
    let deliver = async |alert: &str| {
        let args: Vec<_> = list_args.into_iter().chain(["--deliver", alert]).collect();
        rb(&fixture, &base, &args).await
    };

    for harness in ["codex", "claude"] {
        let (ok, _, err) = approve("duty-operator", harness).await;
        assert!(ok, "{err}");
    }
    let (ok, _, err) = approve("foreign-operator", "dsh").await;
    assert!(!ok && err.contains("No addressable peer"), "{err}");
    let (ok, _, err) = deliver(alert).await;
    assert!(
        !ok && err.contains("no approved DSH alert operator"),
        "{err}"
    );
    let (ok, _, err) = approve("duty-operator", "dsh").await;
    assert!(ok, "{err}");
    let (ok, _, err) = deliver(&"a".repeat(64)).await;
    assert!(
        !ok && err.contains("absent from the retained DSH refusals"),
        "{err}"
    );
    assert!(deliveries.lock().await.is_empty());

    let (ok, _, err) = deliver(alert).await;
    assert!(!ok && err.contains("lost receipt"), "{err}");
    let (ok, receipt, err) = deliver(alert).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&receipt).unwrap(),
        json!({"harness":"dsh","alert_id":alert,"message_id":"msg_dsh_refusal_once"})
    );
    let (ok, replay, err) = deliver(alert).await;
    assert!(ok, "{err}");
    assert_eq!(receipt, replay);
    {
        let posted = deliveries.lock().await;
        assert_eq!(posted.len(), 2);
        assert!(posted[0]["idempotency_key"]
            .as_str()
            .unwrap()
            .starts_with("dsh-refusal-v1-"));
        assert_eq!(
            posted[0]["body"],
            format!(
            "ReasonBraid observed a DSH CONTENT_REFUSED for role {sender}. Retained alert {alert}."
        )
        );
    }
    let (ok, after, err) = rb(&fixture, &base, &list_args).await;
    assert!(ok && after == listed, "{err}");

    // Keep an already-delivered alert and a second observation in local state
    // while no listener or native owner exists.
    let journal = mailbox.join("dsh-refusals");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&journal)
        .unwrap();
    std::fs::OpenOptions::new()
        .mode(0o600)
        .write(true)
        .create_new(true)
        .open(journal.join("state.json"))
        .unwrap()
        .write_all(
            json!({"entries":{(alert):{
                "session_id":"private-session","turn":23,"observed_at":"2026-12-12T12:00:00Z",
            }}})
            .to_string()
            .as_bytes(),
        )
        .unwrap();
    std::fs::write(
        retained.join("state.json"),
        json!({
            "event":{"session":"private-session","turn":24,"outcome":"content_refused"},
            "observed_at":"2026-12-12T12:00:01Z",
        })
        .to_string(),
    )
    .unwrap();
    let (ok, listed, err) = rb(&fixture, &base, &list_args).await;
    assert!(ok, "{err}");
    let observed: Value = serde_json::from_str(&listed).unwrap();
    assert_eq!(observed["alerts"][0]["alert_id"], alert);
    let next = observed["alerts"][1]["alert_id"].as_str().unwrap();
    let control = mailbox.join("managed/control");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&control)
        .unwrap();
    let stopped = control.join("state.json");
    std::fs::OpenOptions::new()
        .mode(0o600)
        .write(true)
        .create_new(true)
        .open(&stopped)
        .unwrap()
        .write_all(b"stop")
        .unwrap();
    let bin = fixture.0.join("bin");
    std::fs::create_dir(&bin).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_rb"), bin.join("rb")).unwrap();
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .unwrap();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let state_arg = state_dir.strip_prefix(root).unwrap().to_str().unwrap();
    let run_host = async || {
        let output = tokio::time::timeout(
            Duration::from_secs(18),
            tokio::process::Command::new("python3")
                .args([
                    "-B",
                    "scripts/project_env.py",
                    "python3",
                    "-B",
                    "deploy/supervise_mailboxes.py",
                    "--once",
                    "--worktree",
                    "--saved-state-dir",
                    state_arg,
                ])
                .current_dir(root)
                .env("PATH", &path)
                .env("NO_PROXY", "127.0.0.1,localhost")
                .kill_on_drop(true)
                .output(),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["enrollments"][0]["role"], "worker");
        assert_eq!(
            report["enrollments"][0]["detail"],
            "Mailbox listener is stopped. Use rb mailbox listener start to resume it."
        );
        assert_eq!(std::fs::read(&stopped).unwrap(), b"stop");
        let (ok, status, err) = rb(
            &fixture,
            &base,
            &[
                "mailbox",
                "listener",
                "status",
                "--as",
                "worker",
                "--harness",
            ],
        )
        .await;
        assert!(ok, "{err}");
        let status: Value = serde_json::from_str(&status).unwrap();
        assert_eq!(status["owned"], false);
        status["dsh_refusal_delivery"].clone()
    };
    let retry = run_host().await;
    assert_eq!(retry["state"], "retrying");
    assert_eq!(retry["reason"], "server_error");
    assert_eq!(retry["http_status"], 503);
    assert_eq!(deliveries.lock().await.len(), 3);
    let recovered = run_host().await;
    assert_eq!(recovered["state"], "delivered");
    assert_eq!(recovered["alert_id"], next);
    assert_eq!(recovered["message_id"], "msg_dsh_automatic");
    assert_eq!(run_host().await["state"], "caught_up");
    assert_eq!(deliveries.lock().await.len(), 4);

    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn claude_terminal_owns_the_exact_session_across_launches() {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
    use tokio::io::{AsyncBufReadExt, BufReader};

    let fixture = Fixture::new();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let config = fixture.0.join("claude-state");
    let alternate = fixture.0.join("other-state");
    for path in [&config, &alternate] {
        std::fs::DirBuilder::new().mode(0o700).create(path).unwrap();
    }
    let private = |path: &std::path::Path| {
        path.strip_prefix(root)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned()
    };
    let config_arg = private(&config);
    let bin = fixture.0.join("bin");
    std::fs::create_dir(&bin).unwrap();
    let claude = bin.join("claude");
    std::fs::write(
        &claude,
        r#"#!/bin/sh
test "$CLAUDE_CODE_DISABLE_AGENT_VIEW:$DISABLE_AUTOUPDATER" = 1:1 || exit 1
if [ "$1" = --print ]; then
    test -z "$REASONBRAID_CLAUDE_TERMINAL_ROLE$REASONBRAID_CLAUDE_TERMINAL_RB" || exit 1
    test "$#" = 8 && test "$2 $3 $4 $5 $6 $7" = '--input-format stream-json --output-format stream-json --verbose --resume' || exit 1
    IFS= read -r frame || exit 1
    test "$frame" = '{"type":"control_request","request_id":"reasonbraid-initialize","request":{"subtype":"initialize"}}' || exit 1
    printf '%s\n' initialized "$8"
    checks=0
    until [ -f "$CLAUDE_CONFIG_DIR/finish-headless" ]; do
        [ "$checks" -lt 100 ] || exit 1
        sleep .1
        checks=$((checks + 1))
    done
else
    test "$REASONBRAID_CLAUDE_TERMINAL_ROLE" = worker && test -x "$REASONBRAID_CLAUDE_TERMINAL_RB" || exit 1
    printf '%s\n' "$1" "$2" "$CLAUDE_CONFIG_DIR" "$TMPDIR"
    printf '%s\n' "$REASONBRAID_CLAUDE_LAUNCH_ID"
    IFS= read -r line && test "$line" = finish
fi
"#,
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_rb"), bin.join("rb")).unwrap();
    let directory = fixture.0.join("state");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "worker".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: AgentRoleId::new().to_string(),
            tenant: TenantId::new().to_string(),
            server: Some(base.clone()),
        },
    );
    state.save(&directory).unwrap();
    let sender = state.principals["worker"].id.clone();
    let tenant = state.principals["worker"].tenant.clone();
    let operator = AgentRoleId::new();
    let deliveries = Arc::new(Mutex::new(Vec::<Value>::new()));
    let router = Router::new()
        .route("/v1/messages/identity", get({
            let sender = sender.clone();
            move |headers: HeaderMap| {
                let sender = sender.clone();
                let tenant = tenant.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], sender);
                    Json(json!({"principal_id":sender,"tenant_id":tenant,"name":"worker"}))
                }
            }
        }))
        .route("/v1/directory/mailbox-peers/resolve", get({
            let sender = sender.clone();
            move |headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                let sender = sender.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], sender);
                    assert_eq!(query["name"], "duty-operator");
                    Json(json!({"role_id":operator}))
                }
            }
        }))
        .route("/v1/messages", post({
            let deliveries = deliveries.clone();
            move |headers: HeaderMap, Json(request): Json<Value>| {
                let sender = sender.clone();
                let deliveries = deliveries.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], sender);
                    assert_eq!(request["recipient_role"], json!(operator));
                    assert_eq!(request["kind"], "other");
                    let mut deliveries = deliveries.lock().await;
                    let Some(original) = deliveries.iter().position(|entry| {
                        entry["idempotency_key"] == request["idempotency_key"]
                    }) else {
                        deliveries.push(request);
                        return (
                            StatusCode::SERVICE_UNAVAILABLE,
                            Json(json!({"code":"temporarily_unavailable","message":"lost receipt"})),
                        );
                    };
                    assert_eq!(deliveries[original], request);
                    deliveries.push(request);
                    let message_id = if original == 0 { "msg_claude_refusal_once" } else { "msg_claude_refusal_automatic" };
                    (
                        StatusCode::OK,
                        Json(json!({
                            "message_id":message_id,"sender_id":sender,
                            "recipient_role":operator,"kind":"other","reply_to":null,"replayed":true,
                        })),
                    )
                }
            }
        }));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .unwrap();
    let command = || {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .current_dir(root)
            .env("PATH", &path)
            .env("REASONBRAID_CLI_STATE", &directory)
            .env("REASONBRAID_SERVER", &base)
            .env("NO_PROXY", "127.0.0.1,localhost");
        command
    };
    fn arguments(config: &str) -> [&str; 7] {
        [
            "mailbox",
            "listener",
            "claude-terminal",
            "--as",
            "worker",
            "--config-dir",
            config,
        ]
    }

    async fn terminal_status(command: tokio::process::Command) -> Value {
        let (ok, out, error) = run_rb(
            command,
            &[
                "mailbox",
                "listener",
                "status",
                "--as",
                "worker",
                "--harness",
            ],
            None,
        )
        .await;
        assert!(ok, "{error}");
        serde_json::from_str::<Value>(&out).unwrap()["claude_terminal"].clone()
    }

    let launch = || {
        command()
            .args(arguments(&config_arg))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    };
    let recover = ["mailbox", "listener", "claude-recover", "--as", "worker"];
    let (ok, out, error) = run_rb(command(), &recover, None).await;
    assert!(
        !ok && out.is_empty() && error.contains("no host-owned"),
        "{error}"
    );
    let mut first = launch();
    let mut output = BufReader::new(first.stdout.take().unwrap()).lines();
    let (opened, launch_id) = tokio::time::timeout(Duration::from_secs(8), async {
        assert_eq!(output.next_line().await.unwrap().unwrap(), "--session-id");
        let id = output.next_line().await.unwrap().unwrap();
        assert_eq!(uuid::Uuid::parse_str(&id).unwrap().to_string(), id);
        assert_eq!(
            std::path::Path::new(&output.next_line().await.unwrap().unwrap()),
            config
        );
        let temporary = PathBuf::from(output.next_line().await.unwrap().unwrap());
        assert!(temporary.starts_with(&directory) && temporary.is_dir());
        let launch_id = output.next_line().await.unwrap().unwrap();
        assert_eq!(
            uuid::Uuid::parse_str(&launch_id).unwrap().to_string(),
            launch_id
        );
        (id, launch_id)
    })
    .await
    .unwrap();
    let (ok, out, error) = run_rb(command(), &arguments(&config_arg), None).await;
    assert!(!ok && out.is_empty() && error.contains("lock"), "{error}");
    fn admission<'a>(session: &'a str, launch: &'a str) -> [&'a str; 11] {
        [
            "mailbox",
            "wake",
            "--as",
            "worker",
            "claude-admission",
            "--session",
            session,
            "--launch",
            launch,
            "--phase",
            "idle",
        ]
    }
    let (ok, out, error) = run_rb(command(), &admission(&opened, &launch_id), None).await;
    assert!(ok, "{error}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"phase": "idle"})
    );
    let wrong_launch = uuid::Uuid::now_v7().to_string();
    let (ok, out, error) = run_rb(command(), &admission(&opened, &wrong_launch), None).await;
    assert!(
        !ok && out.is_empty() && error.contains("owner changed"),
        "{error}"
    );
    let hooks: Value = serde_json::from_str(include_str!(
        "../integrations/claude-mailbox/hooks/hooks.json"
    ))
    .unwrap();
    assert!(hooks["hooks"]["StopFailure"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .contains("mailbox listener claude-session-hook"));
    let report_failure = async |session: &str, owner: &str, cwd: &std::path::Path, code: &str| {
        let mut process = command();
        process
            .env("REASONBRAID_CLAUDE_TERMINAL_ROLE", "worker")
            .env("REASONBRAID_CLAUDE_LAUNCH_ID", owner);
        let payload = json!({
            "hook_event_name":"StopFailure","session_id":session,"cwd":cwd,"error":code,
            "error_details":"private native diagnostic",
            "last_assistant_message":"private native content".repeat(900),
        });
        let (ok, out, err) = run_rb(
            process,
            &["mailbox", "listener", "claude-session-hook"],
            Some(&payload.to_string()),
        )
        .await;
        assert!(ok && out.is_empty(), "{out}: {err}");
    };
    for (session, owner, cwd) in [
        (opened.as_str(), wrong_launch.as_str(), root),
        (wrong_launch.as_str(), launch_id.as_str(), root),
        (opened.as_str(), launch_id.as_str(), config.as_path()),
    ] {
        report_failure(session, owner, cwd, "rate_limit").await;
        assert!(terminal_status(command())
            .await
            .get("last_api_failure")
            .is_none());
    }
    report_failure(&opened, &launch_id, root, "provider_extension_private_tag").await;
    assert_eq!(
        terminal_status(command()).await["last_api_failure"]["error"],
        "unknown"
    );
    report_failure(&opened, &launch_id, root, "rate_limit").await;
    let failure = terminal_status(command()).await;
    assert_eq!(failure["state"], "running");
    assert_eq!(failure["last_api_failure"]["error"], "rate_limit");
    assert!(failure["last_api_failure"]["observed_at"].is_string());
    assert!(!failure.to_string().contains("private native"));
    let report_refusal = async |session: &str, owner: &str, cwd: &std::path::Path, turn: &str| {
        let mut process = command();
        process
            .env("REASONBRAID_CLAUDE_TERMINAL_ROLE", "worker")
            .env("REASONBRAID_CLAUDE_LAUNCH_ID", owner);
        let payload = json!({
            "hook_event_name":"ReasonBraidTurnComplete","session_id":session,"cwd":cwd,
            "reason":"refusal","turn_id":turn,
            "last_assistant_message":"private native refusal text"
        });
        let (ok, out, err) = run_rb(
            process,
            &["mailbox", "listener", "claude-session-hook"],
            Some(&payload.to_string()),
        )
        .await;
        assert!(ok && out.is_empty(), "{out}: {err}");
    };
    let refusal_alerts = async || {
        let (ok, out, err) = run_rb(
            command(),
            &["mailbox", "listener", "claude-refusals", "--as", "worker"],
            None,
        )
        .await;
        assert!(ok, "{err}");
        let report: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(report["harness"], "claude_code");
        assert!(!out.contains("private native refusal text"));
        report["alerts"].clone()
    };
    let binding = std::fs::read_dir(directory.join("listeners"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    report_refusal(&opened, &wrong_launch, root, "fixture-turn-foreign").await;
    assert!(terminal_status(command())
        .await
        .get("last_refusal")
        .is_none());
    assert_eq!(refusal_alerts().await, json!([]));
    report_refusal(&opened, &launch_id, root, "fixture-turn-1").await;
    let first_refusal = terminal_status(command()).await["last_refusal"].clone();
    assert_eq!(first_refusal["turn_id"], "fixture-turn-1");
    assert!(first_refusal["observed_at"].is_string());
    let first_alert = refusal_alerts().await[0].clone();
    assert_eq!(first_alert["session_id"], opened);
    assert_eq!(first_alert["turn_id"], "fixture-turn-1");
    assert_eq!(first_alert["observed_at"], first_refusal["observed_at"]);

    // An older CLI wrote one observation at the same local publication path.
    let legacy = json!({
        "session_id":opened,"launch_id":launch_id,"turn_id":"fixture-turn-1",
        "observed_at":first_refusal["observed_at"],
    });
    std::fs::write(
        binding.join("claude-terminal-refusal/state.json"),
        legacy.to_string(),
    )
    .unwrap();
    assert_eq!(refusal_alerts().await, json!([first_alert]));

    report_refusal(&opened, &launch_id, root, "fixture-turn-2").await;
    let refusal = terminal_status(command()).await["last_refusal"].clone();
    assert_eq!(refusal["turn_id"], "fixture-turn-2");
    let alerts = refusal_alerts().await;
    assert_eq!(alerts.as_array().unwrap().len(), 2);
    assert_eq!(alerts[0], first_alert);
    assert_eq!(alerts[1]["turn_id"], "fixture-turn-2");
    assert_ne!(alerts[0]["alert_id"], alerts[1]["alert_id"]);
    report_refusal(&opened, &launch_id, root, "fixture-turn-1").await;
    assert_eq!(terminal_status(command()).await["last_refusal"], refusal);
    assert_eq!(refusal_alerts().await, alerts);
    first
        .stdin
        .take()
        .unwrap()
        .write_all(b"finish\n")
        .await
        .unwrap();
    assert!(tokio::time::timeout(Duration::from_secs(8), first.wait())
        .await
        .unwrap()
        .unwrap()
        .success());
    assert_eq!(
        terminal_status(command()).await,
        json!({
            "session_id": opened, "state": "exited", "last_api_failure":failure["last_api_failure"],
            "last_refusal":refusal
        })
    );
    assert_eq!(refusal_alerts().await, alerts);
    let alert_id = first_alert["alert_id"].as_str().unwrap();
    let deliver = async |id: &str| {
        run_rb(
            command(),
            &[
                "mailbox",
                "listener",
                "claude-refusals",
                "--as",
                "worker",
                "--deliver",
                id,
            ],
            None,
        )
        .await
    };
    let approve = async |args: &[&str]| {
        let command_args: Vec<_> = [
            "mailbox",
            "listener",
            "policy-operator",
            "duty-operator",
            "--as",
            "worker",
        ]
        .into_iter()
        .chain(args.iter().copied())
        .collect();
        let (ok, _, err) = run_rb(command(), &command_args, None).await;
        assert!(ok, "{err}");
    };
    approve(&[]).await;
    let (ok, _, err) = deliver(alert_id).await;
    assert!(
        !ok && err.contains("no approved Claude Code alert operator"),
        "{err}"
    );
    approve(&["--harness", "claude"]).await;
    let (ok, _, err) = deliver(&"a".repeat(64)).await;
    assert!(!ok && err.contains("absent from the retained"), "{err}");
    assert!(deliveries.lock().await.is_empty());
    let (ok, _, err) = deliver(alert_id).await;
    assert!(!ok && err.contains("lost receipt"), "{err}");
    let (ok, receipt, err) = deliver(alert_id).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&receipt).unwrap(),
        json!({
            "harness":"claude_code","alert_id":alert_id,"message_id":"msg_claude_refusal_once",
        })
    );
    let (ok, replay, err) = deliver(alert_id).await;
    assert!(ok, "{err}");
    assert_eq!(receipt, replay);
    {
        let requests = deliveries.lock().await;
        assert_eq!(requests.len(), 2);
        let body = requests[0]["body"].as_str().unwrap();
        assert!(body.contains(alert_id));
        assert!(
            !body.contains(&opened)
                && !body.contains("fixture-turn")
                && !body.contains("private native")
        );
    }

    let control = binding.join("managed/control");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&control)
        .unwrap();
    let stopped = control.join("state.json");
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&stopped)
        .unwrap()
        .write_all(b"stop")
        .unwrap();
    let stale = "0".repeat(64);
    let (ok, _, err) = run_rb(
        command(),
        &[
            "mailbox",
            "listener",
            "start",
            "--as",
            "worker",
            "--preserve-stop",
            "--if-binding",
            &stale,
        ],
        None,
    )
    .await;
    assert!(!ok && err.contains("expected binding"), "{err}");
    assert_eq!(deliveries.lock().await.len(), 2);

    let run_host = async || {
        let output = tokio::time::timeout(
            Duration::from_secs(18),
            tokio::process::Command::new("python3")
                .args([
                    "-B",
                    "scripts/project_env.py",
                    "python3",
                    "-B",
                    "deploy/supervise_mailboxes.py",
                    "--once",
                    "--worktree",
                    "--saved-state-dir",
                    &private(&directory),
                ])
                .current_dir(root)
                .env("PATH", &path)
                .env("NO_PROXY", "127.0.0.1,localhost")
                .kill_on_drop(true)
                .output(),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["enrollments"][0]["role"], "worker");
        assert_eq!(
            report["enrollments"][0]["detail"],
            "Mailbox listener is stopped. Use rb mailbox listener start to resume it."
        );
        assert_eq!(std::fs::read(&stopped).unwrap(), b"stop");
        terminal_status(command()).await["refusal_delivery"].clone()
    };
    let retry = run_host().await;
    assert_eq!(retry["state"], "retrying");
    assert_eq!(retry["reason"], "server_error");
    assert_eq!(retry["http_status"], 503);
    assert_eq!(deliveries.lock().await.len(), 3);
    let recovered = run_host().await;
    assert_eq!(recovered["state"], "delivered");
    assert_eq!(recovered["alert_id"], alerts[1]["alert_id"]);
    assert_eq!(recovered["message_id"], "msg_claude_refusal_automatic");
    let final_dispatch = run_host().await;
    assert_eq!(final_dispatch["state"], "caught_up");
    assert_eq!(deliveries.lock().await.len(), 4);
    server.abort();
    assert_eq!(refusal_alerts().await, alerts);
    let record = binding.join("claude-terminal-api-failure/state.json");
    let saved_failure = std::fs::read(&record).unwrap();
    std::fs::write(&record, b"invalid").unwrap();
    assert_eq!(
        terminal_status(command()).await,
        json!({
            "session_id":opened,"state":"exited","last_api_failure":{"state":"unavailable"},
            "last_refusal":refusal,"refusal_delivery":final_dispatch
        })
    );
    std::fs::write(&record, saved_failure).unwrap();
    let (ok, out, error) = run_rb(command(), &admission(&opened, &launch_id), None).await;
    assert!(
        !ok && out.is_empty() && error.contains("owner changed"),
        "{error}"
    );

    let mut headless = command()
        .args(recover)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut output = BufReader::new(headless.stdout.take().unwrap()).lines();
    tokio::time::timeout(Duration::from_secs(8), async {
        assert_eq!(output.next_line().await.unwrap().unwrap(), "initialized");
        assert_eq!(output.next_line().await.unwrap().unwrap(), opened);
    })
    .await
    .unwrap();
    let status = terminal_status(command()).await;
    assert_eq!(status["state"], "running");
    assert!(status.get("last_api_failure").is_none());
    assert!(status.get("last_refusal").is_none());
    assert_eq!(refusal_alerts().await, alerts);
    let (ok, out, error) = run_rb(command(), &arguments(&config_arg), None).await;
    assert!(!ok && out.is_empty() && error.contains("lock"), "{error}");
    std::fs::write(config.join("finish-headless"), b"").unwrap();
    assert!(
        tokio::time::timeout(Duration::from_secs(8), headless.wait())
            .await
            .unwrap()
            .unwrap()
            .success()
    );

    let (ok, out, error) = run_rb(command(), &arguments(&private(&alternate)), None).await;
    assert!(
        !ok && out.is_empty() && error.contains("configuration directory"),
        "{error}"
    );
    let mut resumed = launch();
    let mut input = resumed.stdin.take().unwrap();
    let mut output = BufReader::new(resumed.stdout.take().unwrap()).lines();
    tokio::time::timeout(Duration::from_secs(8), async {
        assert_eq!(output.next_line().await.unwrap().unwrap(), "--resume");
        assert_eq!(output.next_line().await.unwrap().unwrap(), opened);
        while terminal_status(command()).await["state"] != "running" {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    resumed.kill().await.unwrap();
    assert_eq!(
        terminal_status(command()).await["state"],
        "owner_unverified"
    );
    let (ok, out, error) = run_rb(command(), &arguments(&config_arg), None).await;
    assert!(
        !ok && out.is_empty() && error.contains("owner is still live"),
        "{error}"
    );
    input.write_all(b"finish\n").await.unwrap();
    drop(input);
    tokio::time::timeout(Duration::from_secs(8), async {
        while output.next_line().await.unwrap().is_some() {}
    })
    .await
    .unwrap();
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn codex_mailbox_wake_resumes_only_ordinary_idle_or_saved_turns() {
    use async_tungstenite::{tokio::accept_async, tungstenite::Message};
    use futures_util::StreamExt;
    use sha2::{Digest, Sha256};
    use tokio::net::{TcpListener, UnixListener};

    let fixture = Fixture::new();
    let socket_dir = Fixture(
        fixture
            .0
            .ancestors()
            .nth(2)
            .unwrap()
            .join(format!("rw-{}", uuid::Uuid::now_v7().simple())),
    );
    std::fs::create_dir(&socket_dir.0).unwrap();
    let path = socket_dir.0.join("s");
    let daemon = UnixListener::bind(&path).unwrap();
    let role = AgentRoleId::new();
    let sender = AgentRoleId::new();
    let thread = uuid::Uuid::now_v7().to_string();
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    state.principals.insert(
        "wake-peer".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.to_string(),
            tenant: TenantId::new().to_string(),
            server: None,
        },
    );
    state.save(&fixture.0.join("state")).unwrap();
    let message = Arc::new(Mutex::new(EventId::new().to_string()));
    let queued = message.clone();
    let router = Router::new().route(
        "/v1/messages",
        get(move |headers: HeaderMap| {
            let queued = queued.clone();
            async move {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                Json(
                    json!({"next":null, "messages":[{"message_id":*queued.lock().await,
                "sender_id":sender, "kind":"question", "created_at":"2026-01-02T00:00:00Z",
                "body":"PRIVATE MAIL BODY MUST STAY IN THE MAILBOX"}]}),
                )
            }
        }),
    );
    let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", http.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(http, router).await.unwrap() });
    let grant = json!({
        "pairing":{"role_id":role,"thread_id":thread,"workspace":fixture.0,"socket":path},
        "senders":[sender],"kinds":["question"],"since":"2026-01-01T00:00:00Z",
        "expires_at":"2099-01-01T00:00:00Z",
    });
    let args = ["mailbox", "wake", "codex-once", "--as", "wake-peer"];
    let input = grant.to_string();
    let mut paused = grant.clone();
    paused["paused"] = json!(true);
    let (ok, out, err) =
        rb_with_input(&fixture, Some(&base), &args, Some(&paused.to_string())).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"status":"inactive_grant"})
    );
    let run = || rb_with_input(&fixture, Some(&base), &args, Some(&input));
    let read = |state: Value| json!({"thread":{"id":thread,"cwd":fixture.0,"status":state}});
    let idle = read(json!({"type":"idle"}));
    let saved = read(json!({"type":"notLoaded"}));
    let completed =
        |id: &str| json!({"data":[{"id":id,"status":"completed","items":[],"error":null}]});
    let mature = completed("prior-turn");
    let empty_queue = || Some(json!({"data":[]}));
    let client_ids = Mutex::new(Vec::<uuid::Uuid>::new());
    let captured_history = |status: &str, error: Value| {
        Some(json!({"useCapturedClientId":true,"status":status,"error":error}))
    };
    let history = || captured_history("completed", Value::Null);
    let check = async |steps: Vec<(&str, Option<Value>)>| {
        let (stream, _) = daemon.accept().await.unwrap();
        let mut socket = accept_async(stream).await.unwrap();
        let mut ids = std::collections::HashSet::new();
        let uses_queue = steps
            .iter()
            .any(|(method, _)| method.starts_with("thread/queue/"));
        for (expected, mut result) in std::iter::once(("initialize", Some(json!({})))).chain(steps)
        {
            let method = expected.strip_suffix(":summary").unwrap_or(expected);
            let request: Value =
                serde_json::from_str(socket.next().await.unwrap().unwrap().to_text().unwrap())
                    .unwrap();
            assert_eq!(request["method"], method);
            let id = request["id"].as_u64().unwrap();
            assert!(ids.insert(id));
            if method == "initialize" && uses_queue {
                assert_eq!(request["params"]["capabilities"]["experimentalApi"], true);
            } else if method == "thread/queue/add" {
                let client_id = request["params"]["clientUserMessageId"].as_str().unwrap();
                let client_uuid = uuid::Uuid::parse_str(client_id).unwrap();
                let mut ids = client_ids.lock().await;
                assert!(!ids.contains(&client_uuid));
                ids.push(client_uuid);
                let prompt = format!(
                    "Check the ReasonBraid mailbox for newly arrived coordination messages and summarize what needs attention.\n\
                     Wake receipt {client_id}. Read the inbox for this arrival."
                );
                assert_eq!(
                    request["params"],
                    json!({"threadId":thread,"clientUserMessageId":client_id,"input":[{"type":"text",
                    "text":prompt}]})
                );
                if result.is_some() {
                    result = Some(json!({"queuedSubmission":{"id":"queue-entry",
                        "clientUserMessageId":client_id,"input":request["params"]["input"]}}));
                }
            } else if method == "thread/queue/list" {
                assert_eq!(request["params"], json!({"threadId":thread,"limit":1}));
            } else if method == "thread/resume" {
                assert_eq!(
                    request["params"],
                    json!({"threadId":thread,"excludeTurns":true})
                );
            } else if method == "thread/items/list" {
                assert_eq!(
                    request["params"],
                    json!({"threadId":thread,"turnId":"wake-turn","limit":2})
                );
                if result.as_ref() == Some(&Value::Null) {
                    let ids = client_ids.lock().await;
                    result = Some(json!({"data":[{"turnId":"wake-turn",
                        "item":{"type":"userMessage","clientId":ids.last().unwrap().to_string()}}],"nextCursor":null}));
                }
            } else if method == "account/rateLimits/read" {
                assert!(request["params"].is_null());
            } else if method == "thread/turns/list" {
                let view = if expected == method {
                    "notLoaded"
                } else {
                    "summary"
                };
                assert_eq!(request["params"]["itemsView"], view);
                if let Some(turn) = result
                    .as_ref()
                    .filter(|turn| turn["useCapturedClientId"] == true)
                {
                    let ids = client_ids.lock().await;
                    let mut items = vec![
                        json!({"type":"userMessage","clientId":ids.last().unwrap().to_string()}),
                    ];
                    if let Some(extra) = turn.get("extraItem") {
                        items.push(extra.clone());
                    }
                    let mut data = Vec::new();
                    if let Some(later) = turn.get("laterTurn") {
                        data.push(later.clone());
                    }
                    data.push(json!({"id":"wake-turn","status":turn["status"],"error":turn["error"],"items":items}));
                    result = Some(json!({"data":data}));
                }
            }
            let Some(result) = result else { return };
            socket
                .send(Message::text(json!({"id":id,"result":result}).to_string()))
                .await
                .unwrap();
            if method == "initialize" {
                assert_eq!(
                    socket.next().await.unwrap().unwrap().to_text().unwrap(),
                    r#"{"method":"initialized"}"#
                );
            }
        }
        assert!(!matches!(socket.next().await, Some(Ok(Message::Text(_)))));
    };

    let run_with_connections = async |connections: Vec<Vec<(&'static str, Option<Value>)>>,
                                      expected| {
        let ((ok, out, err), ()) = tokio::time::timeout(Duration::from_secs(12), async {
            tokio::join!(run(), async {
                for steps in connections {
                    check(steps).await;
                }
            })
        })
        .await
        .unwrap();
        assert!(ok, "{err}");
        assert_eq!(
            serde_json::from_str::<Value>(&out).unwrap(),
            json!({"status":expected})
        );
    };
    let run_with = async |steps, expected| run_with_connections(vec![steps], expected).await;
    let idle_wake = |turn_id, reply| {
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list", Some(completed(turn_id))),
            ("thread/queue/list", empty_queue()),
            ("thread/read", Some(idle.clone())),
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list", Some(completed(turn_id))),
            ("thread/queue/list", empty_queue()),
            ("thread/queue/add", reply),
        ]
    };
    for (status, error) in [
        ("interrupted", Value::Null),
        ("failed", json!({"codexErrorInfo":"cyberPolicy"})),
    ] {
        run_with(
            vec![
                ("thread/read", Some(idle.clone())),
                (
                    "thread/turns/list",
                    Some(json!({
                        "data":[{"id":"prior-turn","status":status,"items":[],"error":error}]
                    })),
                ),
            ],
            "thread_held",
        )
        .await;
    }
    run_with(
        vec![(
            "thread/read",
            Some(read(
                json!({"type":"active","activeFlags":["waitingOnApproval"]}),
            )),
        )],
        "thread_held",
    )
    .await;
    run_with(
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list", Some(mature.clone())),
            (
                "thread/queue/list",
                Some(json!({"data":[{"id":"other-input"}]})),
            ),
        ],
        "thread_held",
    )
    .await;
    let ((ok, out, err), ()) = tokio::time::timeout(Duration::from_secs(12), async {
        tokio::join!(
            run(),
            check(vec![
                ("thread/read", Some(idle.clone())),
                ("thread/turns/list", Some(mature.clone())),
                ("thread/queue/list", empty_queue()),
                ("thread/read", None),
            ])
        )
    })
    .await
    .unwrap();
    assert!(!ok && out.is_empty() && err.contains("Could not confirm the paired Codex wake"));
    run_with(
        vec![
            ("thread/read", Some(saved.clone())),
            ("thread/turns/list", Some(mature.clone())),
            ("thread/queue/list", empty_queue()),
            ("thread/read", Some(saved)),
            ("thread/turns/list", Some(mature.clone())),
            ("thread/resume", Some(idle.clone())),
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list", Some(mature)),
            ("thread/queue/list", empty_queue()),
            ("thread/queue/add", Some(Value::Null)),
        ],
        "submitted",
    )
    .await;
    run_with(
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list:summary", history()),
        ],
        "waiting_for_mail",
    )
    .await;

    *message.lock().await = EventId::new().to_string();
    run_with(idle_wake("wake-turn", Some(Value::Null)), "submitted").await;
    run_with(
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list:summary", history()),
        ],
        "waiting_for_mail",
    )
    .await;
    *message.lock().await = EventId::new().to_string();
    run_with(idle_wake("second-wake", None), "unconfirmed").await;
    run_with(
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list:summary", Some(completed("unrelated"))),
        ],
        "unconfirmed",
    )
    .await;
    run_with(
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list:summary", history()),
        ],
        "waiting_for_mail",
    )
    .await;

    for (status, error, reply, dispatch, pending) in [
        (
            "interrupted",
            Value::Null,
            Some(Value::Null),
            "submitted",
            "pending",
        ),
        (
            "failed",
            json!({"message":"test failure"}),
            None,
            "unconfirmed",
            "unconfirmed",
        ),
    ] {
        *message.lock().await = EventId::new().to_string();
        run_with(idle_wake("prior-completed-turn", reply), dispatch).await;
        run_with(
            vec![
                ("thread/read", Some(idle.clone())),
                (
                    "thread/turns/list:summary",
                    captured_history("inProgress", Value::Null),
                ),
            ],
            pending,
        )
        .await;
        run_with(
            vec![
                ("thread/read", Some(idle.clone())),
                (
                    "thread/turns/list:summary",
                    captured_history(status, error.clone()),
                ),
            ],
            "waiting_for_mail",
        )
        .await;
        *message.lock().await = EventId::new().to_string();
        run_with(
            vec![
                ("thread/read", Some(idle.clone())),
                (
                    "thread/turns/list",
                    Some(json!({"data":[{"id":"wake-turn","status":status,"items":[],"error":error}]})),
                ),
            ],
            "thread_held",
        )
        .await;
        run_with(
            idle_wake("ordinary-user-turn", Some(Value::Null)),
            "submitted",
        )
        .await;
        run_with(
            vec![
                ("thread/read", Some(idle.clone())),
                ("thread/turns/list:summary", history()),
            ],
            "waiting_for_mail",
        )
        .await;
    }

    let quota = json!({"codexErrorInfo":"usageLimitExceeded"});
    *message.lock().await = EventId::new().to_string();
    run_with(
        idle_wake("after-completed-turn", Some(Value::Null)),
        "submitted",
    )
    .await;
    let mut partial = captured_history("failed", quota.clone()).unwrap();
    partial["extraItem"] = json!({"type":"commandExecution"});
    run_with(
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list:summary", Some(partial)),
        ],
        "waiting_for_mail",
    )
    .await;

    *message.lock().await = EventId::new().to_string();
    run_with(
        idle_wake("after-completed-turn", Some(Value::Null)),
        "submitted",
    )
    .await;
    let account = "synthetic-account-id";
    let reset_at = 1_798_000_000i64;
    let bucket = json!({"limitId":"codex", "rateLimitReachedType":"rate_limit_reached",
                        "primary":{"usedPercent":100,"resetsAt":reset_at}});
    for pass in 0..2 {
        let mut steps = vec![
            ("thread/read", Some(idle.clone())),
            (
                "thread/turns/list:summary",
                captured_history("failed", quota.clone()),
            ),
        ];
        if pass == 0 {
            steps.push((
                "account/rateLimits/read",
                Some(json!({
                    "accountId":account, "ordinaryUsageAllowed":false,
                    "rateLimits":bucket, "rateLimitsByLimitId":{"codex":bucket},
                })),
            ));
        }
        run_with(steps, "quota_held").await;
    }
    let bindings = fixture.0.join("state/listeners");
    let binding = std::fs::read_dir(bindings)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let ledger = std::fs::read_dir(binding.join("wake-receipts"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join("state.json");
    let saved = std::fs::read_to_string(&ledger).unwrap();
    assert!(!saved.contains(account));
    let saved: Value = serde_json::from_str(&saved).unwrap();
    let denial = &saved["pending"]["quota_observation"]["denial"];
    assert_eq!(
        *denial,
        json!({"account_digest":format!("{:x}", Sha256::digest(account.as_bytes())),
                              "window_reset_at":reset_at})
    );

    let mut recovered = captured_history("failed", quota.clone()).unwrap();
    recovered["laterTurn"] = json!({"id":"quota-recovered", "status":"completed", "error":null,
                                    "items":[{"type":"agentMessage"}]});
    let mut changed_grant = grant.clone();
    changed_grant["senders"] = json!([sender, AgentRoleId::new()]);
    let changed_input = changed_grant.to_string();
    let ((ok, out, err), ()) = tokio::time::timeout(Duration::from_secs(12), async {
        tokio::join!(
            rb_with_input(&fixture, Some(&base), &args, Some(&changed_input)),
            check(vec![
                ("thread/read", Some(idle.clone())),
                ("thread/turns/list:summary", Some(recovered.clone())),
            ])
        )
    })
    .await
    .unwrap();
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"status":"quota_held"})
    );

    run_with(
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list:summary", Some(recovered.clone())),
            (
                "thread/items/list",
                Some(json!({"data":[],"nextCursor":"next-page"})),
            ),
        ],
        "quota_held",
    )
    .await;

    let proof = || {
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list:summary", Some(recovered.clone())),
            ("thread/items/list", Some(Value::Null)),
        ]
    };
    run_with_connections(
        vec![
            proof(),
            vec![
                ("thread/read", Some(idle.clone())),
                ("thread/turns/list", Some(completed("different-turn"))),
            ],
        ],
        "thread_held",
    )
    .await;
    let previous_count = client_ids.lock().await.len();
    run_with_connections(
        vec![proof(), idle_wake("quota-recovered", Some(Value::Null))],
        "submitted",
    )
    .await;
    assert_eq!(client_ids.lock().await.len(), previous_count + 1);
    run_with(
        vec![
            ("thread/read", Some(idle.clone())),
            ("thread/turns/list:summary", history()),
        ],
        "waiting_for_mail",
    )
    .await;
    assert_eq!(client_ids.lock().await.len(), previous_count + 1);

    *message.lock().await = EventId::new().to_string();
    run_with(
        idle_wake("after-completed-turn", Some(Value::Null)),
        "submitted",
    )
    .await;
    let native_error = read(json!({"type":"systemError"}));
    let usage = |id: &str, allowed| {
        Some(json!({
            "accountId":id, "ordinaryUsageAllowed":allowed, "rateLimits":bucket,
            "rateLimitsByLimitId":{"codex":bucket},
        }))
    };
    let limits = |reply| {
        vec![
            ("thread/read", Some(native_error.clone())),
            (
                "thread/turns/list:summary",
                captured_history("failed", quota.clone()),
            ),
            ("account/rateLimits/read", reply),
        ]
    };
    run_with(limits(usage(account, Some(false))), "quota_held").await;

    let mark_due = || {
        let mut saved: Value = serde_json::from_slice(&std::fs::read(&ledger).unwrap()).unwrap();
        saved["pending"]["quota_observation"]["checked_at"] = json!("2026-01-03T00:00:00Z");
        std::fs::write(&ledger, saved.to_string()).unwrap();
    };
    for sample in [usage(account, None), usage("different-account", Some(true))] {
        mark_due();
        run_with(limits(sample), "quota_held").await;
    }

    let proof = || {
        let mut steps = limits(usage(account, Some(true)));
        steps.push(("thread/items/list", Some(Value::Null)));
        steps
    };
    let failed = || {
        Some(json!({"data":[{"id":"wake-turn","status":"failed",
                                        "error":quota,"items":[]}]}))
    };
    let prepare_retry = |allowed| {
        vec![
            ("thread/read", Some(native_error.clone())),
            ("thread/turns/list", failed()),
            ("thread/queue/list", empty_queue()),
            ("thread/read", Some(native_error.clone())),
            ("thread/read", Some(native_error.clone())),
            ("thread/turns/list", failed()),
            ("account/rateLimits/read", usage(account, Some(allowed))),
        ]
    };
    mark_due();
    run_with_connections(vec![proof(), prepare_retry(false)], "thread_held").await;

    mark_due();
    let previous_count = client_ids.lock().await.len();
    let mut enqueue = prepare_retry(true);
    enqueue.extend([
        ("thread/queue/list", empty_queue()),
        ("thread/queue/add", Some(Value::Null)),
    ]);
    run_with_connections(vec![proof(), enqueue], "submitted").await;
    assert_eq!(client_ids.lock().await.len(), previous_count + 1);
    run_with(
        vec![
            ("thread/read", Some(native_error)),
            (
                "thread/turns/list:summary",
                captured_history("failed", quota),
            ),
        ],
        "quota_held",
    )
    .await;
    assert_eq!(client_ids.lock().await.len(), previous_count + 1);
    server.abort();
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn codex_mailbox_watcher_catches_arrivals_and_waits_for_safe_admission() {
    check_codex_mailbox_watcher(false).await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn managed_codex_mailbox_wake_owns_one_subscription_and_recovers() {
    check_codex_mailbox_watcher(true).await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
async fn check_codex_mailbox_watcher(managed: bool) {
    use async_tungstenite::{tokio::accept_async, tungstenite::Message};
    use axum::body::Body;
    use futures_util::{stream, StreamExt};
    use reasonbraid_core::UtcTimestamp;
    use tokio::{
        io::{AsyncBufReadExt, BufReader},
        net::{TcpListener, UnixListener},
        sync::broadcast,
        time::timeout,
    };

    #[derive(PartialEq, Eq)]
    enum Phase {
        Busy,
        Idle,
        Interrupted,
    }

    let fixture = Fixture::new();
    let socket_dir = Fixture(
        fixture
            .0
            .ancestors()
            .nth(2)
            .unwrap()
            .join(format!("rw-{}", uuid::Uuid::now_v7().simple())),
    );
    std::fs::create_dir(&socket_dir.0).unwrap();
    let path = socket_dir.0.join("s");
    let role = AgentRoleId::new();
    let sender = AgentRoleId::new();
    let thread = uuid::Uuid::now_v7().to_string();
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    state.principals.insert(
        "watch-peer".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.to_string(),
            tenant: TenantId::new().to_string(),
            server: None,
        },
    );
    state.save(&fixture.0.join("state")).unwrap();

    let messages = Arc::new(Mutex::new(Vec::<Value>::new()));
    let read_statuses = Arc::new(Mutex::new(BTreeMap::<String, Value>::new()));
    let subscriptions = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let origin_subscriptions = subscriptions.clone();
    let (events, _) = broadcast::channel::<Option<&'static str>>(8);
    let origin_messages = messages.clone();
    let origin_read_statuses = read_statuses.clone();
    let origin_events = events.clone();
    let router = Router::new()
        .route(
            "/v1/messages/metadata",
            get(move |headers: HeaderMap| {
                let messages = origin_messages.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                    Json(json!({"next":null,"messages":*messages.lock().await}))
                }
            }),
        )
        .route(
            "/v1/messages/{message_id}/read-status",
            get(move |headers: HeaderMap, Path(message_id): Path<String>| {
                let statuses = origin_read_statuses.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                    statuses
                        .lock()
                        .await
                        .get(&message_id)
                        .cloned()
                        .map(Json)
                        .ok_or(StatusCode::NOT_FOUND)
                }
            }),
        )
        .route(
            "/v1/messages/events",
            get(move |headers: HeaderMap| {
                origin_subscriptions.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let changes = origin_events.subscribe();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                    let ready =
                        Ok::<_, std::io::Error>(Bytes::from_static(b"event: ready\ndata: {}\n\n"));
                    let changes = stream::unfold(changes, |mut changes| async move {
                        let event = changes.recv().await.ok()??;
                        Some((Ok(Bytes::from_static(event.as_bytes())), changes))
                    });
                    (
                        [(header::CONTENT_TYPE, "text/event-stream")],
                        Body::from_stream(stream::once(async { ready }).chain(changes)),
                    )
                }
            }),
        );
    let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", http.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(http, router).await.unwrap() });

    let now = UtcTimestamp::now();
    let grant = json!({
        "pairing":{"role_id":role,"thread_id":thread,"workspace":fixture.0,"socket":path},
        "senders":[sender],"kinds":if managed { vec!["question", "reply"] } else { vec!["question"] },
        "since":now.checked_add_millis(-10_000).unwrap(),
        "expires_at":now.checked_add_millis(if managed { 90_000 } else { 18_000 }).unwrap(),
    });
    let configure = async |grant: &Value| {
        rb_with_input(
            &fixture,
            Some(&base),
            &["mailbox", "wake", "codex-configure", "--as", "watch-peer"],
            Some(&grant.to_string()),
        )
        .await
    };
    let status = async || {
        let (ok, out, err) = rb(
            &fixture,
            &base,
            &[
                "mailbox",
                "listener",
                "status",
                "--stream",
                "--harness",
                "--as",
                "watch-peer",
            ],
        )
        .await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let stop = async |child: &mut tokio::process::Child| {
        let (ok, _, err) = rb(
            &fixture,
            &base,
            &["mailbox", "listener", "stop", "--as", "watch-peer"],
        )
        .await;
        assert!(ok, "{err}");
        assert!(timeout(Duration::from_secs(8), child.wait())
            .await
            .unwrap()
            .unwrap()
            .success());
    };
    let spawn = || {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        if managed {
            command.args(["mailbox", "listener", "run"]);
        } else {
            command.args(["mailbox", "wake", "codex-watch"]);
        }
        command
            .args(["--as", "watch-peer"])
            .env("REASONBRAID_SERVER", &base)
            .env("REASONBRAID_CLI_STATE", fixture.0.join("state"))
            .env("NO_PROXY", "127.0.0.1,localhost")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    };
    if managed {
        let mut wrong_role = grant.clone();
        wrong_role["pairing"]["role_id"] = json!(AgentRoleId::new());
        let (ok, _, err) = configure(&wrong_role).await;
        assert!(!ok && err.contains("differs"), "{err}");
        let mut wrong_workspace = grant.clone();
        wrong_workspace["pairing"]["workspace"] = json!(fixture.0.ancestors().nth(4).unwrap());
        let (ok, _, err) = configure(&wrong_workspace).await;
        assert!(!ok && err.contains("in this Git worktree"), "{err}");
        let (ok, out, err) = configure(&grant).await;
        assert!(ok && out.contains("configured"), "{out}: {err}");
        assert_eq!(status().await["codex_wake"]["state"], "configured");
    }
    let mut child = spawn();
    if !managed {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(grant.to_string().as_bytes())
            .await
            .unwrap();
    }
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let wait = async |output: &mut tokio::io::Lines<_>, expected: &str| {
        timeout(Duration::from_secs(22), async {
            if managed {
                loop {
                    let current = status().await;
                    if (expected == "watching"
                        && current["codex_wake"]["state"] == "watching"
                        && current["stream"] == "ready")
                        || current["codex_wake"]["last_attempt"]["status"] == expected
                    {
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
            while let Some(line) = output.next_line().await.unwrap() {
                let value: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(value.as_object().unwrap().len(), 1);
                if value["status"] == expected {
                    return;
                }
                assert_ne!(value["status"], "inactive_grant", "expected {expected}");
            }
            panic!("watcher finished before reaching {expected}");
        })
        .await
        .unwrap();
    };
    let incoming = |kind| {
        json!({"message_id":EventId::new(),"sender_id":sender,"kind":kind,
            "created_at":now})
    };
    let changed = Some("event: mailbox_changed\ndata: {}\n\n");
    let deliver = async |message: Value, read_status: Option<Value>| {
        let id = message["message_id"].as_str().unwrap().to_owned();
        if let Some(read_status) = read_status {
            read_statuses.lock().await.insert(id.clone(), read_status);
        }
        messages.lock().await.push(message);
        events.send(changed).unwrap();
        id
    };
    let check_terminal =
        async |message_id: &str, index: usize, native_status, read_status: Value| {
            let current = status().await;
            let observed = &current["codex_wake"]["last_wake"];
            assert_eq!(observed["message_id"], message_id);
            assert_eq!(
                observed["turn"],
                json!({"id":format!("wake-turn-{index}"),"status":native_status})
            );
            assert_eq!(observed["read_status"], read_status);
        };

    wait(
        &mut output,
        if managed {
            "watching"
        } else {
            "waiting_for_mail"
        },
    )
    .await;
    messages.lock().await.push(incoming("other"));
    events.send(changed).unwrap();
    if managed {
        wait(&mut output, "waiting_for_mail").await;
    } else {
        assert!(timeout(Duration::from_millis(250), output.next_line())
            .await
            .is_err());
    }
    let first = incoming(if managed { "reply" } else { "question" });
    let opened = json!({"opened_at":now,"acknowledged_at":now,"expired":false});
    let mut first_read = opened.clone();
    first_read["message_id"] = first["message_id"].clone();
    let first_id = deliver(first, Some(first_read)).await;
    wait(&mut output, "daemon_unavailable").await;

    let daemon = UnixListener::bind(&path).unwrap();
    let phase = Arc::new(Mutex::new(Phase::Busy));
    let history = Arc::new(Mutex::new(Vec::<(String, &'static str)>::new()));
    let mock_phase = phase.clone();
    let mock_history = history.clone();
    let workspace = fixture.0.clone();
    let app = tokio::spawn(async move {
        loop {
            let (stream, _) = daemon.accept().await.unwrap();
            let mut socket = accept_async(stream).await.unwrap();
            while let Some(Ok(Message::Text(payload))) = socket.next().await {
                let request: Value = serde_json::from_str(&payload).unwrap();
                let Some(id) = request["id"].as_u64() else {
                    assert_eq!(request["method"], "initialized");
                    continue;
                };
                let phase = mock_phase.lock().await;
                let mut history = mock_history.lock().await;
                let code = match request["method"].as_str().unwrap() {
                    "initialize" => json!({}),
                    "thread/read" => {
                        let status = match *phase {
                            Phase::Busy => json!({"type":"active","activeFlags":[]}),
                            _ => json!({"type":"idle"}),
                        };
                        json!({"thread":{"id":thread,"cwd":workspace,"status":status}})
                    }
                    "thread/turns/list" if request["params"]["itemsView"] == "summary" => {
                        let data: Vec<_> = history
                            .iter()
                            .enumerate()
                            .rev()
                            .map(|(index, (client_id, status))| {
                                json!({"id":format!("wake-turn-{index}"),
                                    "status":status,
                                "items":[{"type":"userMessage","clientId":client_id}]})
                            })
                            .collect();
                        json!({"data":data})
                    }
                    "thread/turns/list" => {
                        let status = if *phase == Phase::Interrupted {
                            "interrupted"
                        } else {
                            "completed"
                        };
                        json!({"data":[{"id":"prior-turn","status":status,"items":[]}]})
                    }
                    "thread/queue/list" => json!({"data":[]}),
                    "thread/queue/add" => {
                        assert!(*phase == Phase::Idle);
                        assert!(history.iter().all(|(_, status)| *status != "inProgress"));
                        let params = &request["params"];
                        assert_eq!(params["threadId"], thread);
                        let client_id = params["clientUserMessageId"].as_str().unwrap();
                        assert_eq!(params["input"][0]["text"], format!(
                            "Check the ReasonBraid mailbox for newly arrived coordination messages and summarize what needs attention.\n\
                             Wake receipt {client_id}. Read the inbox for this arrival."
                        ));
                        assert!(!history.iter().any(|(prior, _)| prior == client_id));
                        history.push((client_id.into(), "inProgress"));
                        json!({"queuedSubmission":{"clientUserMessageId":client_id}})
                    }
                    method => panic!("unexpected Codex method {method}"),
                };
                socket
                    .send(Message::text(json!({"id":id,"result":code}).to_string()))
                    .await
                    .unwrap();
            }
        }
    });

    wait(&mut output, "thread_held").await;
    *phase.lock().await = Phase::Idle;
    wait(&mut output, "submitted").await;
    assert_eq!(history.lock().await.len(), 1);

    let second = incoming("question");
    let unread = json!({"opened_at":null,"acknowledged_at":null,"expired":false});
    let mut second_read = unread.clone();
    second_read["message_id"] = second["message_id"].clone();
    let second_id = deliver(second, Some(second_read)).await;
    wait(&mut output, "pending").await;
    assert_eq!(history.lock().await.len(), 1);
    history.lock().await[0].1 = "completed";
    wait(&mut output, "submitted").await;
    if managed {
        check_terminal(&first_id, 0, "completed", opened).await;
    }
    history.lock().await[1].1 = "completed";
    wait(&mut output, "waiting_for_mail").await;
    assert_eq!(history.lock().await.len(), 2);
    assert_eq!(subscriptions.load(std::sync::atomic::Ordering::Relaxed), 1);

    // At rest, only a new stream's ready event can surface this backlog.
    if managed {
        check_terminal(&second_id, 1, "completed", unread.clone()).await;
        let opened_without_ack = json!({"opened_at":now,"acknowledged_at":null,"expired":false});
        for (index, (native_status, mut read_status, expected)) in [
            ("interrupted", unread.clone(), unread),
            (
                "interrupted",
                opened_without_ack.clone(),
                opened_without_ack.clone(),
            ),
            ("failed", opened_without_ack, Value::Null),
        ]
        .into_iter()
        .enumerate()
        {
            let index = index + 2;
            let message = incoming("question");
            read_status["message_id"] = if native_status == "failed" {
                json!(first_id) // A mismatched response must never serve as read evidence.
            } else {
                message["message_id"].clone()
            };
            let id = deliver(message, Some(read_status)).await;
            wait(&mut output, "submitted").await;
            assert_eq!(history.lock().await.len(), index + 1);
            history.lock().await[index].1 = native_status;
            wait(&mut output, "waiting_for_mail").await;
            check_terminal(&id, index, native_status, expected).await;
        }
        let before_stop = status().await["codex_wake"]["last_wake"].clone();
        stop(&mut child).await;
        let stopped = status().await;
        assert_eq!(stopped["codex_wake"]["state"], "configured");
        assert!(stopped["codex_wake"]["last_attempt"].is_null());
        assert!(!before_stop.is_null());
        assert_eq!(stopped["codex_wake"]["last_wake"], before_stop);
    }
    let previous_wakes = history.lock().await.len();
    *phase.lock().await = Phase::Interrupted;
    messages.lock().await.push(incoming("question"));
    if managed {
        child = spawn();
        output = BufReader::new(child.stdout.take().unwrap()).lines();
    } else {
        events.send(None).unwrap();
    }
    wait(&mut output, "thread_held").await;
    assert_eq!(history.lock().await.len(), previous_wakes);

    let mut paused = grant;
    paused["paused"] = json!(true);
    paused["expires_at"] = json!(UtcTimestamp::now().checked_add_millis(10_000).unwrap());
    if managed {
        *phase.lock().await = Phase::Idle;
        wait(&mut output, "submitted").await;
        assert_eq!(history.lock().await.len(), previous_wakes + 1);
        let (ok, _, err) = configure(&paused).await;
        assert!(ok, "{err}");
        assert_eq!(status().await["codex_wake"]["state"], "inactive");
        assert_eq!(status().await["stream"], "ready");
        history.lock().await[previous_wakes].1 = "completed";
        messages.lock().await.push(incoming("reply"));
        events.send(changed).unwrap();
        wait(&mut output, "inactive_grant").await;
        assert_eq!(history.lock().await.len(), previous_wakes + 1);
        stop(&mut child).await;
        app.abort();
        server.abort();
        return;
    }
    wait(&mut output, "inactive_grant").await;
    assert!(child.wait().await.unwrap().success());
    let (ok, out, err) = rb_with_input(
        &fixture,
        Some(&base),
        &["mailbox", "wake", "codex-watch", "--as", "watch-peer"],
        Some(&paused.to_string()),
    )
    .await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"status":"inactive_grant"})
    );
    app.abort();
    server.abort();
}

type Requests = Arc<Mutex<Vec<(String, Value)>>>;

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn policy_review_uses_prior_task_findings_without_reopening_the_turn() {
    use async_tungstenite::{tokio::accept_async, tungstenite::Message};
    use axum::body::Body;
    use futures_util::StreamExt;
    use reasonbraid_core::UtcTimestamp;
    use tokio::io::{AsyncBufReadExt, BufReader};

    let fixture = Fixture::new();
    let socket_dir = Fixture(
        fixture
            .0
            .ancestors()
            .nth(2)
            .unwrap()
            .join(format!("pr-{}", uuid::Uuid::now_v7().simple())),
    );
    std::fs::create_dir(&socket_dir.0).unwrap();
    let socket_path = socket_dir.0.join("s");
    let observer = AgentRoleId::new().to_string();
    let peer = AgentRoleId::new();
    let thread = uuid::Uuid::now_v7().to_string();
    let tenant = TenantId::new().to_string();
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    state.principals.insert(
        "coordinator".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: observer.clone(),
            tenant: tenant.clone(),
            server: None,
        },
    );
    let state_dir = fixture.0.join("state");
    state.save(&state_dir).unwrap();
    let original = std::fs::read(state_dir.join("state.json")).unwrap();
    let own_role = observer.clone();
    let delivery_sender = observer.clone();
    let operator = AgentRoleId::new();
    let automatic_operator = AgentRoleId::new();
    let deliveries = Arc::new(Mutex::new(Vec::<Value>::new()));
    let delivery_requests = deliveries.clone();
    let router = Router::new().route(
        "/v1/directory/mailbox-peers/resolve",
        get(
            move |headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                let observer = observer.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], observer);
                    let destination = match query["name"].as_str() {
                        "enrolled-peer" => peer,
                        "duty-operator" => automatic_operator,
                        other => panic!("unexpected peer lookup {other}"),
                    };
                    Json(json!({"role_id":destination}))
                }
            },
        ),
    ).route("/v1/messages/identity", get(move |headers: HeaderMap| {
        let own_role = own_role.clone();
        let tenant = tenant.clone();
        async move {
            assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], own_role);
            Json(json!({"principal_id":own_role,"tenant_id":tenant,"name":"reasonbraid-codex"}))
        }
    }))
    .route(
        "/v1/messages",
        get(|| async { Json(json!({"next":null,"messages":[]})) }).post(
            move |headers: HeaderMap, Json(request): Json<Value>| {
                let delivery_sender = delivery_sender.clone();
                let requests = delivery_requests.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], delivery_sender);
                    let recipient = &request["recipient_role"];
                    let message_id = if *recipient == json!(operator) {
                        "msg_policy_alert_once"
                    } else {
                        assert_eq!(*recipient, json!(automatic_operator));
                        "msg_policy_automatic_once"
                    };
                    assert_eq!(request["kind"], "other");
                    let mut requests = requests.lock().await;
                    if let Some(first) = requests
                        .iter()
                        .find(|other| other["idempotency_key"] == request["idempotency_key"])
                    {
                        assert_eq!(first, &request);
                    } else {
                        requests.push(request);
                        return (
                            StatusCode::SERVICE_UNAVAILABLE,
                            Json(json!({"code":"temporarily_unavailable","message":"lost receipt"})),
                        );
                    }
                    let recipient = recipient.clone();
                    requests.push(request);
                    (
                        StatusCode::OK,
                        Json(json!({
                            "message_id":message_id,"sender_id":delivery_sender,
                            "recipient_role":recipient,"kind":"other","reply_to":null,"replayed":true,
                        })),
                    )
                }
            },
        ),
    )
    .route("/v1/messages/events", get(|| async {
        let ready = Ok::<_, std::io::Error>(Bytes::from_static(b"event: ready\ndata: {}\n\n"));
        let stream = futures_util::stream::once(async { ready })
            .chain(futures_util::stream::pending());
        ([(header::CONTENT_TYPE, "text/event-stream")], Body::from_stream(stream))
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let daemon = tokio::net::UnixListener::bind(&socket_path).unwrap();
    let pairing =
        json!({"role_id":peer,"thread_id":thread,"workspace":fixture.0,"socket":socket_path})
            .to_string();
    let own_pairing = json!({"role_id":state.principals["coordinator"].id,"thread_id":thread,"workspace":fixture.0,"socket":socket_path}).to_string();
    let prefix = [
        "mailbox",
        "policy-review",
        "--project",
        "project-a",
        "--task",
        "TASK.1",
    ];
    let respond = |turns: Vec<Value>| {
        let daemon = &daemon;
        let thread = &thread;
        let worktree = &fixture.0;
        async move {
            let (stream, _) = daemon.accept().await.unwrap();
            let mut socket = accept_async(stream).await.unwrap();
            let initialize = socket.next().await.unwrap().unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(initialize.to_text().unwrap()).unwrap()["method"],
                "initialize"
            );
            socket
                .send(Message::text(r#"{"id":1,"result":{}}"#))
                .await
                .unwrap();
            let initialized = socket.next().await.unwrap().unwrap();
            assert_eq!(
                initialized.to_text().unwrap(),
                r#"{"method":"initialized"}"#
            );
            let request = socket.next().await.unwrap().unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(request.to_text().unwrap()).unwrap(),
                json!({
                    "id":2,"method":"thread/read","params":{"threadId":thread,"includeTurns":false}
                })
            );
            socket
                .send(Message::text(
                    json!({"id":2,"result":{"thread":{"id":thread,"cwd":worktree,"status":{"type":"systemError"}}}}).to_string(),
                ))
                .await
                .unwrap();
            let request = socket.next().await.unwrap().unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(request.to_text().unwrap()).unwrap(),
                json!({
                    "id":3,"method":"thread/turns/list","params":{"threadId":thread,"itemsView":"notLoaded","limit":20}
                })
            );
            socket
                .send(Message::text(
                    json!({"id":3,"result":{"data":turns}}).to_string(),
                ))
                .await
                .unwrap();
            assert!(!matches!(socket.next().await, Some(Ok(Message::Text(_)))));
        }
    };

    let first = uuid::Uuid::now_v7().to_string();
    let second = uuid::Uuid::now_v7().to_string();
    let unrelated = uuid::Uuid::now_v7().to_string();
    let own_turn = uuid::Uuid::now_v7().to_string();
    let completed = uuid::Uuid::now_v7().to_string();
    let pending = uuid::Uuid::now_v7().to_string();
    let mut case_id = String::new();
    let mut own_review = None;
    for (turn, statuses, error, own_session, wait) in [
        (&first, &["failed"][..], "cyberPolicy", false, None),
        (&first, &["failed"][..], "cyberPolicy", false, None),
        (&second, &["failed"][..], "cyberPolicy", false, None),
        (
            &unrelated,
            &["failed"][..],
            "usageLimitExceeded",
            false,
            None,
        ),
        (
            &own_turn,
            &["inProgress", "failed"][..],
            "cyberPolicy",
            true,
            Some("8"),
        ),
        (&completed, &["completed"][..], "", true, Some("8")),
        (&pending, &["inProgress"][..], "", true, Some("1")),
    ] {
        let (peer_name, input) = if own_session {
            ("reasonbraid-codex", own_pairing.as_str())
        } else {
            ("enrolled-peer", pairing.as_str())
        };
        let mut args: Vec<_> = prefix
            .into_iter()
            .chain(["observe", peer_name, "--turn", turn])
            .collect();
        if let Some(wait) = wait {
            args.extend(["--wait-seconds", wait]);
        }
        let metadata = async {
            for &status in statuses {
                respond(vec![json!({
                    "id":turn,"status":status,"items":[],
                    "completedAt": (status != "inProgress").then_some(1700000000),
                    "error": (status == "failed").then(|| json!({
                        "codexErrorInfo":error,"message":"private original diagnostic"
                    }))
                })])
                .await;
            }
        };
        let ((ok, out, err), ()) = tokio::time::timeout(Duration::from_secs(12), async {
            tokio::join!(
                rb_with_input(&fixture, Some(&base), &args, Some(input)),
                metadata
            )
        })
        .await
        .unwrap();
        if turn == &unrelated {
            assert!(!ok && out.is_empty() && err.contains("typed policy stop"));
            continue;
        }
        assert!(ok, "{err}");
        assert!(
            !out.contains(&thread)
                && !out.contains(turn)
                && !out.contains("private original diagnostic")
        );
        let receipt: Value = serde_json::from_str(&out).unwrap();
        if turn == &completed || turn == &pending {
            let expected = if turn == &completed {
                "ended_without_policy_stop"
            } else {
                "watch_expired"
            };
            assert_eq!(receipt["state"], expected);
            assert_eq!(receipt["created"], false);
            assert!(receipt.get("case").is_none());
            continue;
        }
        assert_eq!(receipt["case"]["error"], "cyberPolicy");
        if turn == &own_turn {
            own_review = Some(receipt["case"].clone());
        }
        if case_id.is_empty() {
            assert_eq!(receipt["created"], true);
            assert_eq!(receipt["case"]["prior"], Value::Null);
            case_id = receipt["case"]["case_id"].as_str().unwrap().to_owned();
            let args: Vec<_> = prefix
                .into_iter()
                .chain([
                    "record",
                    "--case",
                    &case_id,
                    "--finding",
                    "likely-false-positive",
                    "--reason",
                    "Reviewed the intended local test.",
                ])
                .collect();
            let (ok, out, err) = rb(&fixture, &base, &args).await;
            assert!(ok, "{err}");
            assert_eq!(
                serde_json::from_str::<Value>(&out).unwrap()["case"]["finding"],
                "likely_false_positive"
            );
        } else if turn == &first {
            assert_eq!(receipt["created"], false);
            assert_eq!(receipt["case"]["case_id"], case_id);
        } else {
            assert_eq!(receipt["created"], true);
            assert_eq!(receipt["case"]["state"], "needs_operator_review");
            assert_eq!(receipt["case"]["finding"], Value::Null);
            assert_eq!(
                receipt["case"]["prior"],
                json!({"case_id":case_id,"finding":"likely_false_positive"})
            );
        }
    }
    let scan = [
        "mailbox",
        "session-state",
        "reasonbraid-codex",
        "--policy-stops",
        "--json",
    ];
    let typed_stop = json!({
        "id":own_turn,"status":"failed","items":[],"completedAt":1700000000,
        "error":{"codexErrorInfo":"cyberPolicy","message":"private original diagnostic"}
    });
    let other_failure = json!({
        "id":unrelated,"status":"failed","items":[],"error":{"codexErrorInfo":"usageLimitExceeded"}
    });
    let running = json!({"id":pending,"status":"inProgress","items":[]});
    let mut previous = None;
    for (turns, count) in [
        (vec![other_failure.clone(), running.clone()], 0),
        (
            vec![running.clone(), other_failure.clone(), typed_stop.clone()],
            1,
        ),
        (vec![typed_stop.clone(), running, other_failure], 1),
    ] {
        let scanned_turns = turns.len();
        let ((ok, out, err), ()) = tokio::time::timeout(Duration::from_secs(8), async {
            tokio::join!(
                rb_with_input(&fixture, Some(&base), &scan, Some(&own_pairing)),
                respond(turns)
            )
        })
        .await
        .unwrap();
        assert!(ok, "{err}");
        assert!(!out.contains(&thread) && !out.contains(&own_turn));
        assert!(!out.contains("private original diagnostic"));
        let reply: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(reply["scanned_turns"], scanned_turns);
        assert_eq!(reply["harness"], "codex");
        let stops = reply["policy_stops"].as_array().unwrap();
        assert_eq!(stops.len(), count);
        if let Some(stop) = stops.first() {
            assert_eq!(stop["error"], "cyberPolicy");
            assert_eq!(stop["completed_at_unix_s"], 1700000000);
            assert_eq!(stop["stop_id"].as_str().unwrap().len(), 64);
            if let Some(previous) = &previous {
                assert_eq!(previous, stop);
            }
            previous = Some(stop.clone());
        }
    }
    let launch_monitor = |peer_name: &str| {
        tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"))
            .args([
                "mailbox",
                "session-state",
                peer_name,
                "--policy-stops",
                "--watch",
            ])
            .env("REASONBRAID_SERVER", &base)
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env("NO_PROXY", "127.0.0.1,localhost")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    };
    for restarting in [false, true] {
        let mut monitor = launch_monitor("reasonbraid-codex");
        monitor
            .stdin
            .take()
            .unwrap()
            .write_all(own_pairing.as_bytes())
            .await
            .unwrap();
        let mut output = BufReader::new(monitor.stdout.take().unwrap()).lines();
        let mut page = typed_stop.clone();
        if restarting {
            page["items"] = json!([{}]);
        }
        let (line, ()) = tokio::time::timeout(Duration::from_secs(8), async {
            tokio::join!(output.next_line(), respond(vec![page]))
        })
        .await
        .unwrap();
        let report: Value = serde_json::from_str(&line.unwrap().unwrap()).unwrap();
        assert_eq!(report["retained"], 1);
        if restarting {
            assert_eq!(report["state"], "unavailable");
            assert_eq!(report["new"], json!([]));
            let (line, ()) = tokio::time::timeout(Duration::from_secs(8), async {
                tokio::join!(output.next_line(), respond(vec![typed_stop.clone()]))
            })
            .await
            .unwrap();
            let recovered: Value = serde_json::from_str(&line.unwrap().unwrap()).unwrap();
            assert_eq!(recovered["state"], "observed");
            assert_eq!(recovered["retained"], 1);
            assert_eq!(recovered["new"], json!([]));
        } else {
            assert_eq!(report["state"], "observed");
            assert_eq!(report["new"][0]["stop"], previous.as_ref().unwrap().clone());
            assert!(report["new"][0]["first_observed_at_ms"].is_i64());
        }
        monitor.kill().await.unwrap();
    }
    let typed_turn = |status: &str, error: &str| {
        json!({
            "id": uuid::Uuid::now_v7().to_string(), "status": status, "items": [],
            "error": {"codexErrorInfo": error, "message": "private original diagnostic"}
        })
    };
    let extra_codes = ["bioPolicy", "misalignmentPolicyViolation"];
    let protected_turns = extra_codes.map(|code| typed_turn("failed", code));
    let mut monitor = launch_monitor("enrolled-peer");
    monitor
        .stdin
        .take()
        .unwrap()
        .write_all(pairing.as_bytes())
        .await
        .unwrap();
    let mut output = BufReader::new(monitor.stdout.take().unwrap()).lines();
    let mut page = protected_turns.to_vec();
    page.push(typed_turn("failed", "policyCapacityUnavailable"));
    page.push(typed_turn("inProgress", "bioPolicy"));
    let (line, ()) = tokio::time::timeout(Duration::from_secs(8), async {
        tokio::join!(output.next_line(), respond(page))
    })
    .await
    .unwrap();
    let report: Value = serde_json::from_str(&line.unwrap().unwrap()).unwrap();
    assert_eq!(report["state"], "observed");
    assert_eq!(report["retained"], 2);
    monitor.kill().await.unwrap();
    let mut case_ids = BTreeMap::new();
    for (index, turn) in protected_turns.into_iter().enumerate() {
        let code = extra_codes[index];
        let turn_id = turn["id"].as_str().unwrap().to_owned();
        let stop = &report["new"][index]["stop"];
        assert_eq!(stop["error"], code);
        let args = [
            "mailbox",
            "policy-review",
            "--project",
            "policy-types",
            "--task",
            "TASK.1",
            "observe",
            "enrolled-peer",
            "--turn",
            turn_id.as_str(),
        ];
        let ((ok, out, err), ()) = tokio::time::timeout(Duration::from_secs(8), async {
            tokio::join!(
                rb_with_input(&fixture, Some(&base), &args, Some(&pairing)),
                respond(vec![turn])
            )
        })
        .await
        .unwrap();
        assert!(ok, "{err}");
        let receipt: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(receipt["case"]["error"], code);
        assert_eq!(receipt["case"]["stop_id"], stop["stop_id"]);
        case_ids.insert(code, receipt["case"]["case_id"].clone());
    }
    let status_args = ["mailbox", "listener", "status", "--stream", "--harness"];
    let listener_status = async || {
        let (ok, out, err) = rb(&fixture, &base, &status_args).await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let wait_status = async |expected: &str| {
        tokio::time::timeout(Duration::from_secs(8), async {
            loop {
                let status = listener_status().await;
                if status["stream"] == "ready" && status["codex_policy"]["state"] == expected {
                    return status;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .unwrap()
    };
    let configure = async |grant: &Value| {
        let (ok, _, err) = rb_with_input(
            &fixture,
            Some(&base),
            &["mailbox", "wake", "codex-configure"],
            Some(&grant.to_string()),
        )
        .await;
        assert!(ok, "{err}");
    };
    let now = UtcTimestamp::now();
    let mut grant = json!({
        "pairing": serde_json::from_str::<Value>(&own_pairing).unwrap(),
        "senders": [peer],
        "kinds": ["question"],
        "since": now.checked_add_millis(-1_000).unwrap(),
        "expires_at": now.checked_add_millis(60_000).unwrap(),
    });
    let mut later_stop = typed_stop.clone();
    later_stop["id"] = json!(uuid::Uuid::now_v7().to_string());
    let spawn_worker = || {
        tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"))
            .args(["mailbox", "listener", "run"])
            .env("REASONBRAID_SERVER", &base)
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env("NO_PROXY", "127.0.0.1,localhost")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    };
    let stop_worker = async |worker: &mut tokio::process::Child| {
        let (ok, _, err) = rb(&fixture, &base, &["mailbox", "listener", "stop"]).await;
        assert!(ok, "{err}");
        assert!(tokio::time::timeout(Duration::from_secs(8), worker.wait())
            .await
            .unwrap()
            .unwrap()
            .success());
    };
    for restarting in [false, true] {
        let mut worker = spawn_worker();
        if !restarting {
            tokio::time::timeout(Duration::from_secs(8), async {
                loop {
                    let status = listener_status().await;
                    if status["stream"] == "ready" {
                        assert!(status.get("codex_policy").is_none());
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            })
            .await
            .unwrap();
            configure(&grant).await;
        }
        let (status, ()) = tokio::time::timeout(Duration::from_secs(8), async {
            tokio::join!(wait_status("observed"), respond(vec![later_stop.clone()]))
        })
        .await
        .unwrap();
        assert_eq!(status["codex_policy"]["retained"], 2);
        assert!(status["codex_policy"]["observed_at_ms"].is_i64());
        assert!(status["codex_wake"]["last_attempt"].is_null());
        if restarting {
            grant["paused"] = json!(true);
            configure(&grant).await;
            assert!(wait_status("inactive").await["codex_policy"]
                .get("retained")
                .is_none());
            assert!(
                tokio::time::timeout(Duration::from_millis(100), daemon.accept())
                    .await
                    .is_err()
            );
        }
        stop_worker(&mut worker).await;
    }
    drop(daemon);
    let alerts =
        async |peer_name: &str, pairing_input: &str, id: Option<&str>, project: Option<&str>| {
            let mut args = vec![
                "mailbox",
                "session-state",
                peer_name,
                "--policy-stops",
                "--retained",
                "--json",
            ];
            if let Some(id) = id {
                args.extend(["--ack-stop", id]);
            }
            if let Some(project) = project {
                args.extend(["--review-project", project]);
            }
            rb_with_input(&fixture, Some(&base), &args, Some(pairing_input)).await
        };
    let (ok, out, err) = alerts("enrolled-peer", &pairing, None, Some("policy-types")).await;
    assert!(ok, "{err}");
    let classified: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(classified["retained"], 2);
    for alert in classified["pending"].as_array().unwrap() {
        assert_eq!(
            alert["review_case"]["case_id"],
            case_ids[alert["stop"]["error"].as_str().unwrap()]
        );
    }
    let (ok, out, err) = alerts("reasonbraid-codex", &own_pairing, None, None).await;
    assert!(ok, "{err}");
    let pending: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(pending["retained"], 2);
    assert_eq!(pending["acknowledged"], 0);
    assert_eq!(pending["pending"].as_array().unwrap().len(), 2);
    assert_eq!(pending["pending"][0]["stop"], *previous.as_ref().unwrap());
    let stop_id = pending["pending"][0]["stop"]["stop_id"].as_str().unwrap();
    let own_review = own_review.unwrap();
    assert_eq!(own_review["stop_id"], stop_id);
    let case_link = json!({"project":"project-a","task":"TASK.1","case_id":own_review["case_id"]});
    let (ok, out, err) = alerts("reasonbraid-codex", &own_pairing, None, Some("project-a")).await;
    assert!(ok, "{err}");
    let linked: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(linked["pending"][0]["review_case"], case_link);
    assert!(linked["pending"][1].get("review_case").is_none());
    assert!(!out.contains(&thread) && !out.contains(&own_turn));
    let (ok, _, err) = alerts("enrolled-peer", &pairing, Some(stop_id), None).await;
    assert!(
        !ok && err.contains("absent from the authorized pairing"),
        "{err}"
    );
    let (ok, first_receipt, err) =
        alerts("reasonbraid-codex", &own_pairing, Some(stop_id), None).await;
    assert!(ok, "{err}");
    let receipt: Value = serde_json::from_str(&first_receipt).unwrap();
    assert_eq!(receipt["stop_id"], stop_id);
    assert!(receipt["acknowledged_at_ms"].is_i64());
    let (ok, replay_receipt, err) =
        alerts("reasonbraid-codex", &own_pairing, Some(stop_id), None).await;
    assert!(ok, "{err}");
    assert_eq!(replay_receipt, first_receipt);
    let (ok, out, err) = alerts("reasonbraid-codex", &own_pairing, None, None).await;
    assert!(ok, "{err}");
    let remaining: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(remaining["retained"], 2);
    assert_eq!(remaining["acknowledged"], 1);
    assert_eq!(remaining["pending"], json!([pending["pending"][1]]));
    let pending_id = remaining["pending"][0]["stop"]["stop_id"].as_str().unwrap();
    let deliver = async |destination: &str, project: Option<&str>| {
        let mut args = vec![
            "mailbox",
            "session-state",
            "reasonbraid-codex",
            "--policy-stops",
            "--retained",
            "--deliver-stop",
            stop_id,
            "--to-operator",
            destination,
            "--json",
        ];
        if let Some(project) = project {
            args.extend(["--review-project", project]);
        }
        rb_with_input(&fixture, Some(&base), &args, Some(&own_pairing)).await
    };
    let (ok, _, err) = deliver(&state.principals["coordinator"].id, None).await;
    assert!(!ok && err.contains("separate operator mailbox"), "{err}");
    let destination = operator.to_string();
    let (ok, _, err) = deliver(&destination, None).await;
    assert!(!ok && err.contains("lost receipt"), "{err}");
    let (ok, delivered, err) = deliver(&destination, None).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&delivered).unwrap(),
        json!({"harness":"codex","message_id":"msg_policy_alert_once","stop_id":stop_id})
    );
    let (ok, replayed, err) = deliver(&destination, Some("project-b")).await;
    assert!(ok, "{err}");
    assert_eq!(replayed, delivered);
    let (ok, replayed, err) = deliver(&destination, Some("project-a")).await;
    assert!(ok, "{err}");
    let enriched: Value = serde_json::from_str(&replayed).unwrap();
    assert_eq!(enriched["message_id"], "msg_policy_alert_once");
    assert_eq!(enriched["stop_id"], stop_id);
    assert_eq!(enriched["review_case"], case_link);
    {
        let requests = deliveries.lock().await;
        assert_eq!(requests.len(), 2);
        let body = requests[0]["body"].as_str().unwrap();
        assert!(body.contains(stop_id) && body.contains("Codex policy interruption"));
        assert!(!body.contains(&thread) && !body.contains(fixture.0.to_str().unwrap()));
    }
    let (ok, out, err) = alerts("reasonbraid-codex", &own_pairing, None, None).await;
    assert!(ok, "{err}");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), remaining);
    grant["paused"] = json!(false);
    grant["expires_at"] = json!(UtcTimestamp::now().checked_add_millis(45_000).unwrap());
    configure(&grant).await;
    let mut worker = spawn_worker();
    let status = wait_status("unavailable").await;
    assert!(status["codex_policy"].get("operator_delivery").is_none());
    let (ok, _, err) = rb(
        &fixture,
        &base,
        &["mailbox", "listener", "policy-operator", "duty-operator"],
    )
    .await;
    assert!(ok, "{err}");
    let wait_delivery = async |delivery: &str| {
        tokio::time::timeout(Duration::from_secs(8), async {
            loop {
                let status = listener_status().await;
                if status["stream"] == "ready"
                    && status["codex_policy"]["state"] == "unavailable"
                    && status["codex_policy"]["operator_delivery"] == delivery
                {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .unwrap();
    };
    wait_delivery("retrying").await;
    assert_eq!(deliveries.lock().await.len(), 3);
    stop_worker(&mut worker).await;
    let mut worker = spawn_worker();
    wait_delivery("queued").await;
    wait_delivery("caught_up").await;
    stop_worker(&mut worker).await;
    {
        let requests = deliveries.lock().await;
        assert_eq!(requests.len(), 4);
        assert_eq!(requests[2], requests[3]);
        assert_ne!(
            requests[0]["idempotency_key"],
            requests[2]["idempotency_key"]
        );
        assert_eq!(requests[2]["recipient_role"], json!(automatic_operator));
        assert!(requests[2]["body"].as_str().unwrap().contains(pending_id));
    }

    let status: Vec<_> = prefix.into_iter().chain(["status"]).collect();
    let (ok, out, err) = rb(&fixture, &base, &status).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["cases"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let mut unrelated_project = status;
    unrelated_project[3] = "project-b";
    let (ok, out, err) = rb(&fixture, &base, &unrelated_project).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["cases"],
        json!([])
    );
    let mut unrelated_task = unrelated_project;
    unrelated_task[3] = "project-a";
    unrelated_task[5] = "TASK.2";
    let (ok, out, err) = rb(&fixture, &base, &unrelated_task).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["cases"],
        json!([])
    );
    assert_eq!(
        std::fs::read(state_dir.join("state.json")).unwrap(),
        original
    );
    server.abort();
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn waiting_check_in_survives_reopen_and_refuses_a_stale_revision() {
    use async_tungstenite::{tokio::accept_async, tungstenite::Message};
    use futures_util::StreamExt;
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    let socket_dir = Fixture(
        fixture
            .0
            .ancestors()
            .nth(2)
            .unwrap()
            .join(format!("rc-{}", uuid::Uuid::now_v7().simple())),
    );
    std::fs::create_dir(&socket_dir.0).unwrap();
    let socket_path = socket_dir.0.join("daemon.sock");
    let peer = AgentRoleId::new();
    let observer = AgentRoleId::new().to_string();
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    state.principals.insert(
        "coordinator".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: observer.clone(),
            tenant: TenantId::new().to_string(),
            server: None,
        },
    );
    let store = fixture.0.join("state");
    state.save(&store).unwrap();
    let original = std::fs::read(store.join("state.json")).unwrap();
    let router = Router::new().route(
        "/v1/directory/mailbox-peers/resolve",
        get(
            move |headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                let observer = observer.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], observer);
                    assert_eq!(query["name"], "waiting-peer");
                    Json(json!({"role_id": peer}))
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    let status = ["mailbox", "check-in", "status", "waiting-peer", "--json"];
    let (ok, out, err) = rb(&fixture, &base, &status).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"state":"none"})
    );
    assert!(!store.join("check-ins").exists());

    let mut pairing = json!({
        "role_id": AgentRoleId::new(),
        "thread_id": uuid::Uuid::now_v7().to_string(),
        "workspace": fixture.0,
        "socket": socket_path,
    });
    let now = time::UtcDateTime::now();
    let rfc3339 = time::format_description::well_known::Rfc3339;
    let at = (now + time::Duration::hours(1)).format(&rfc3339).unwrap();
    let later = (now + time::Duration::hours(2)).format(&rfc3339).unwrap();
    let expires = (now + time::Duration::hours(3)).format(&rfc3339).unwrap();
    let mut arm = [
        "mailbox",
        "check-in",
        "arm",
        "waiting-peer",
        "--at",
        &at,
        "--expires-at",
        &expires,
        "--json",
    ];
    let (ok, out, err) =
        rb_with_input(&fixture, Some(&base), &arm, Some(&pairing.to_string())).await;
    assert!(!ok && out.is_empty() && err.contains("differs from the authorized pairing"));
    assert!(!store.join("check-ins").exists());
    pairing["role_id"] = json!(peer);
    let input = pairing.to_string();

    let (ok, scheduled, err) = rb_with_input(&fixture, Some(&base), &arm, Some(&input)).await;
    assert!(ok, "{err}");
    let receipt: Value = serde_json::from_str(&scheduled).unwrap();
    assert_eq!(receipt["state"], "armed");
    let revision = receipt["revision"].as_str().unwrap();
    assert!(!scheduled.contains(pairing["thread_id"].as_str().unwrap()));
    assert!(!scheduled.contains(&peer.to_string()));
    assert!(!scheduled.contains("daemon.sock"));
    let (ok, out, err) = rb_with_input(&fixture, Some(&base), &arm, Some(&input)).await;
    assert!(ok, "{err}");
    assert_eq!(out, scheduled);
    let (ok, out, err) = rb(&fixture, &base, &status).await;
    assert!(ok, "{err}");
    assert_eq!(out, scheduled);

    arm[5] = &later;
    let (ok, out, err) = rb_with_input(&fixture, Some(&base), &arm, Some(&input)).await;
    assert!(!ok && out.is_empty() && err.contains("revision changed"));
    let replace: Vec<_> = arm.into_iter().chain(["--replace", revision]).collect();
    #[cfg(debug_assertions)]
    {
        use std::os::unix::process::ExitStatusExt;
        let mut interrupted = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        let mut child = interrupted
            .args(&replace)
            .env("REASONBRAID_SERVER", &base)
            .env("REASONBRAID_CLI_STATE", &store)
            .env("NO_PROXY", "127.0.0.1,localhost")
            .env("REASONBRAID_CLI_KILL_AT", "publish:FileSynced")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .await
            .unwrap();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(8), child.wait())
                .await
                .unwrap()
                .unwrap()
                .signal(),
            Some(9)
        );
        let (ok, out, err) = rb(&fixture, &base, &status).await;
        assert!(ok, "{err}");
        assert_eq!(out, scheduled);
    }
    let (ok, out, err) = rb_with_input(&fixture, Some(&base), &replace, Some(&input)).await;
    assert!(ok, "{err}");
    let replacement: Value = serde_json::from_str(&out).unwrap();
    let current = replacement["revision"].as_str().unwrap();
    assert_ne!(current, revision);
    let mut cancel = [
        "mailbox",
        "check-in",
        "cancel",
        "waiting-peer",
        "--revision",
        revision,
        "--json",
    ];
    let (ok, out, err) = rb(&fixture, &base, &cancel).await;
    assert!(!ok && out.is_empty() && err.contains("revision changed"));
    cancel[5] = current;
    let (ok, cancelled, err) = rb(&fixture, &base, &cancel).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&cancelled).unwrap()["state"],
        "cancelled"
    );
    let (ok, out, err) = rb_with_input(&fixture, Some(&base), &replace, Some(&input)).await;
    assert!(ok, "{err}");
    assert_eq!(out, cancelled);
    assert_eq!(std::fs::read(store.join("state.json")).unwrap(), original);

    let due = (now - time::Duration::minutes(1)).format(&rfc3339).unwrap();
    arm[5] = &due;
    let arm_now: Vec<_> = arm.into_iter().chain(["--replace", current]).collect();
    let (ok, out, err) = rb_with_input(&fixture, Some(&base), &arm_now, Some(&input)).await;
    assert!(ok, "{err}");
    let due: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(due["state"], "due");
    let due_revision = due["revision"].as_str().unwrap();

    let stub = fixture.0.join("codex");
    let calls = fixture.0.join("wake-calls");
    std::fs::write(
        &stub,
        "#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"$RB_CHECK_IN_CALLS\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o700)).unwrap();
    let path = std::env::join_paths(std::iter::once(fixture.0.clone()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let watch = |revision: &str| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .args([
                "mailbox",
                "check-in",
                "watch",
                "waiting-peer",
                "--revision",
                revision,
                "--json",
            ])
            .env("REASONBRAID_SERVER", &base)
            .env("REASONBRAID_CLI_STATE", &store)
            .env("PATH", &path)
            .env("RB_CHECK_IN_CALLS", &calls);
        run_rb(command, &[], Some(&input))
    };
    let (ok, out, err) = watch(current).await;
    assert!(!ok && out.is_empty() && err.contains("revision changed"));
    let (ok, out, err) = watch(due_revision).await;
    assert!(!ok && out.is_empty() && err.contains("daemon unavailable"));
    assert!(!calls.exists());

    let daemon = tokio::net::UnixListener::bind(&socket_path).unwrap();
    let mut submitted_revision = due_revision.to_owned();
    for (status, dispatch) in [
        (json!({"type":"active","activeFlags":[]}), None),
        (json!({"type":"idle"}), Some("submitted")),
        (json!({"type":"idle"}), Some("unconfirmed")),
    ] {
        if dispatch == Some("unconfirmed") {
            std::fs::write(&stub, "#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"$RB_CHECK_IN_CALLS\"\nprintf 'warning: failed to resume\\n' >&2\n").unwrap();
        }
        let expected_at = if dispatch.is_some() {
            let future = time::UtcDateTime::now() + time::Duration::seconds(2);
            let future_time = future.format(&rfc3339).unwrap();
            let mut future_arms = arm;
            future_arms[5] = &future_time;
            let replace: Vec<_> = future_arms
                .into_iter()
                .chain(["--replace", &submitted_revision])
                .collect();
            let (ok, out, err) = rb_with_input(&fixture, Some(&base), &replace, Some(&input)).await;
            assert!(ok, "{err}");
            let receipt: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(receipt["state"], "armed");
            submitted_revision = receipt["revision"].as_str().unwrap().to_owned();
            Some(future.unix_timestamp_nanos().div_euclid(1_000_000))
        } else {
            None
        };
        let answer_metadata = async {
            let (stream, _) = daemon.accept().await.unwrap();
            if let Some(expected_at) = expected_at {
                assert!(
                    time::UtcDateTime::now()
                        .unix_timestamp_nanos()
                        .div_euclid(1_000_000)
                        >= expected_at
                );
            }
            let mut socket = accept_async(stream).await.unwrap();
            let initialize = socket.next().await.unwrap().unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(initialize.to_text().unwrap()).unwrap()["method"],
                "initialize"
            );
            socket
                .send(Message::text(r#"{"id":1,"result":{}}"#))
                .await
                .unwrap();
            let initialized = socket.next().await.unwrap().unwrap();
            assert_eq!(
                initialized.to_text().unwrap(),
                r#"{"method":"initialized"}"#
            );
            let read = socket.next().await.unwrap().unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(read.to_text().unwrap()).unwrap(),
                json!({
                    "id":2,"method":"thread/read","params":{"threadId":pairing["thread_id"],"includeTurns":false}
                })
            );
            let response = json!({"id":2,"result":{"thread":{"id":pairing["thread_id"],"cwd":fixture.0,"status":status}}});
            socket
                .send(Message::text(response.to_string()))
                .await
                .unwrap();
        };
        let ((ok, out, err), ()) = tokio::time::timeout(Duration::from_secs(12), async {
            tokio::join!(watch(&submitted_revision), answer_metadata)
        })
        .await
        .unwrap();
        assert_eq!(ok, dispatch.is_some(), "{err}");
        if let Some(dispatch) = dispatch {
            assert_eq!(
                serde_json::from_str::<Value>(&out).unwrap()["dispatch"],
                dispatch
            );
            let before = std::fs::read_to_string(&calls).unwrap();
            let (ok, out, err) = watch(&submitted_revision).await;
            assert!(ok, "{err}");
            assert_eq!(
                serde_json::from_str::<Value>(&out).unwrap()["dispatch"],
                dispatch
            );
            assert_eq!(std::fs::read_to_string(&calls).unwrap(), before);
        } else {
            assert!(err.contains("Observed running"));
            assert!(!calls.exists());
        }
    }
    drop(daemon);
    let call = std::fs::read_to_string(&calls).unwrap();
    let parameters: Vec<_> = call.lines().collect();
    assert_eq!(parameters.len(), 16);
    assert_eq!(parameters[..8], parameters[8..]);
    assert_eq!(
        &parameters[..4],
        [
            "queue",
            "--thread",
            pairing["thread_id"].as_str().unwrap(),
            "--remote"
        ]
    );
    assert_eq!(parameters[4], format!("unix://{}", socket_path.display()));
    assert_eq!(&parameters[5..7], ["--resume", "--message"]);
    let (ok, out, err) = watch(&submitted_revision).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["dispatch"],
        "unconfirmed"
    );
    assert_eq!(std::fs::read_to_string(&calls).unwrap(), call);
    server.abort();
}

async fn role_inbox(
    State(requests): State<Requests>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Json<Value> {
    let query = uri.query().unwrap();
    requests.lock().await.push((
        headers[reasonbraid_cli::PRINCIPAL_HEADER]
            .to_str()
            .unwrap()
            .to_owned(),
        json!(query),
    ));
    if query.contains("after=") {
        return Json(json!({"messages":[],"next":null}));
    }
    Json(json!({
        "messages":[{
            "message_id":"msg_01", "kind":"question", "sender_id":"test-sender",
            "body":"Can we build now?\n\u{001b}[2J",
        }],
        "next":"msg_01",
    }))
}

#[tokio::test]
async fn role_inbox_reuses_the_saved_role_and_lists_mail_without_writes() {
    let fixture = Fixture::new();
    let human = HumanPrincipalId::new().to_string();
    let role = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let requests: Requests = Arc::default();
    let router = Router::new()
        .route("/v1/messages", get(role_inbox))
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let args = ["mailbox", "inbox"];

    let (ok, out, err) = rb(&fixture, &base, &args).await;
    assert!(!ok && out.is_empty() && err.contains("No agent role is saved"));

    let directory = fixture.0.join("state");
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    for (name, kind, id) in [("alice", "human", human), ("worker", "role", role.clone())] {
        state.principals.insert(
            name.into(),
            StoredPrincipal {
                kind: kind.into(),
                id,
                tenant: tenant.clone(),
                server: None,
            },
        );
    }
    state.save(&directory).unwrap();
    let before = std::fs::read(directory.join("state.json")).unwrap();

    let (ok, out, err) = rb(&fixture, &base, &args).await;
    assert!(ok, "{err}");
    assert!(out.contains("Can we build now?") && out.contains("--after msg_01"));
    assert!(!out.contains('\u{001b}'));

    let json_args = [
        "mailbox", "inbox", "--as", "worker", "--limit", "1", "--after", "msg_01", "--json",
    ];
    let (ok, out, err) = rb(&fixture, &base, &json_args).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"messages":[],"next":null})
    );

    let (ok, out, err) = rb(&fixture, &base, &["mailbox", "inbox", "--as", "alice"]).await;
    assert!(!ok && out.is_empty() && err.contains("Choose an enrolled agent role"));
    assert_eq!(std::fs::read(directory.join("state.json")).unwrap(), before);

    state.principals.insert(
        "second-worker".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: AgentRoleId::new().to_string(),
            tenant,
            server: None,
        },
    );
    state.save(&directory).unwrap();
    let (ok, out, err) = rb(&fixture, &base, &args).await;
    assert!(!ok && out.is_empty() && err.contains("Choose one with --as ROLE_NAME"));
    assert_eq!(
        *requests.lock().await,
        [
            (role.clone(), json!("limit=20")),
            (role, json!("limit=1&after=msg_01")),
        ]
    );
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_wake_candidates_filter_new_mail_without_exposing_contents() {
    let fixture = Fixture::new();
    let recipient = AgentRoleId::new().to_string();
    let permitted = AgentRoleId::new().to_string();
    let also_permitted = AgentRoleId::new().to_string();
    let other = AgentRoleId::new().to_string();
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    state.principals.insert(
        "worker".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: recipient.clone(),
            tenant: TenantId::new().to_string(),
            server: None,
        },
    );
    let directory = fixture.0.join("state");
    state.save(&directory).unwrap();
    let before = std::fs::read(directory.join("state.json")).unwrap();

    let message = |id: &str, sender: &str, kind: &str, created_at: &str| {
        json!({
            "message_id": id,
            "sender_id": sender,
            "kind": kind,
            "created_at": created_at,
            "body": "Private message contents",
        })
    };
    let recent = "2026-10-25T00:00:01Z";
    let first = json!({
        "messages": [
            message("msg_old", &permitted, "question", "2026-10-24T23:59:59Z"),
            message("msg_equal", &permitted, "question", "2026-10-25T00:00:00Z"),
            message("msg_unapproved_sender", &other, "question", recent),
            message("msg_unapproved_kind", &permitted, "other", recent)
        ],
        "next": "msg_unapproved_kind",
    });
    let second = json!({
        "messages": [
            message("msg_first_candidate", &permitted, "question", recent),
            message("msg_second_candidate", &also_permitted, "feature_request", recent)
        ],
        "next": null,
    });
    let requests: Requests = Arc::default();
    let router = Router::new()
        .route(
            "/v1/messages",
            get(
                move |State(requests): State<Requests>,
                      Query(query): Query<BTreeMap<String, String>>,
                      headers: HeaderMap| {
                    let body = if query.contains_key("after") {
                        assert_eq!(query["after"], "msg_unapproved_kind");
                        second.clone()
                    } else {
                        first.clone()
                    };
                    async move {
                        requests.lock().await.push((
                            headers[reasonbraid_cli::PRINCIPAL_HEADER]
                                .to_str()
                                .unwrap()
                                .to_owned(),
                            json!(query),
                        ));
                        Json(body)
                    }
                },
            ),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let mut args = vec![
        "mailbox",
        "wake",
        "candidates",
        "--as",
        "worker",
        "--sender",
        &permitted,
        "--sender",
        &also_permitted,
        "--kind",
        "question",
        "--kind",
        "feature_request",
        "--since",
        "2026-10-25T01:00:00+01:00",
        "--limit",
        "4",
    ];
    let (ok, out, err) = rb(&fixture, &base, &args).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"message_ids": [], "next": "msg_unapproved_kind"})
    );

    args.extend(["--after", "msg_unapproved_kind"]);
    let (ok, out, err) = rb(&fixture, &base, &args).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"message_ids": ["msg_first_candidate", "msg_second_candidate"], "next": null})
    );
    assert_eq!(std::fs::read(directory.join("state.json")).unwrap(), before);
    assert_eq!(
        *requests.lock().await,
        [
            (recipient.clone(), json!({"limit": "4"})),
            (
                recipient,
                json!({"limit": "4", "after": "msg_unapproved_kind"})
            ),
        ]
    );
    server.abort();
    let _ = server.await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn mailbox_wake_receipt_reserves_once_and_recovers_across_invocations() {
    let fixture = Fixture::new();
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    let tenant = TenantId::new().to_string();
    for role in ["worker", "other-worker"] {
        state.principals.insert(
            role.into(),
            StoredPrincipal {
                kind: "role".into(),
                id: AgentRoleId::new().to_string(),
                tenant: tenant.clone(),
                server: None,
            },
        );
    }
    let directory = fixture.0.join("state");
    state.save(&directory).unwrap();
    let before = std::fs::read(directory.join("state.json")).unwrap();

    async fn call(
        fixture: &Fixture,
        role: &str,
        session: &str,
        receipt_args: &[&str],
    ) -> (bool, String, String) {
        let mut args = vec![
            "mailbox",
            "wake",
            "--as",
            role,
            "receipt",
            "--session",
            session,
        ];
        args.extend_from_slice(receipt_args);
        rb(fixture, "http://127.0.0.1:9", &args).await
    }

    fn response(result: (bool, String, String)) -> Value {
        let (ok, out, err) = result;
        assert!(ok, "{err}");
        serde_json::from_str(&out).unwrap()
    }

    async fn claude(fixture: &Fixture, session: &str, action: &[&str]) -> (bool, String, String) {
        let mut args = vec!["--harness", "claude"];
        args.extend_from_slice(action);
        call(fixture, "worker", session, &args).await
    }

    async fn dsh(fixture: &Fixture, session: &str, action: &[&str]) -> (bool, String, String) {
        let mut args = vec!["--harness", "dsh"];
        args.extend_from_slice(action);
        call(fixture, "worker", session, &args).await
    }

    let session = "pi-session";
    let first = call(&fixture, "worker", session, &["reserve", "msg_first"]);
    let second = call(&fixture, "worker", session, &["reserve", "msg_second"]);
    let (first, second) = tokio::join!(first, second);
    let mut reserved = Vec::new();
    for (ok, out, err) in [first, second] {
        if ok {
            let result: Value = serde_json::from_str(&out).unwrap();
            if result["status"] == "reserved" {
                reserved.push(result["receipt"].clone());
            } else {
                assert_eq!(result["status"], "busy");
            }
        } else {
            assert!(err.contains("state lock"), "{err}");
        }
    }
    assert_eq!(reserved.len(), 1);
    let receipt = &reserved[0];
    let id = receipt["id"].as_str().unwrap();
    let message = receipt["message_id"].as_str().unwrap();
    let other_message = if message == "msg_first" {
        "msg_second"
    } else {
        "msg_first"
    };

    let inspect = || call(&fixture, "worker", session, &["status"]);
    assert_eq!(
        response(inspect().await),
        json!({"status":"pending","receipt":receipt})
    );
    assert_eq!(
        response(call(&fixture, "worker", session, &["reserve", message]).await),
        json!({"status":"pending","receipt":receipt})
    );
    assert_eq!(
        response(call(&fixture, "worker", session, &["reserve", other_message]).await),
        json!({"status":"busy","receipt":receipt})
    );
    let (ok, _, err) = call(&fixture, "worker", "different-session", &["settle", id]).await;
    assert!(!ok && err.contains("No matching wake receipt"));
    let (ok, _, err) = call(&fixture, "other-worker", session, &["settle", id]).await;
    assert!(!ok && err.contains("No matching wake receipt"));
    assert_eq!(response(inspect().await)["receipt"], *receipt);

    for _ in 0..2 {
        assert_eq!(
            response(call(&fixture, "worker", session, &["settle", id]).await),
            json!({"status":"settled","receipt":receipt})
        );
    }
    assert_eq!(
        response(inspect().await),
        json!({"status":"idle","receipt":null})
    );
    assert_eq!(
        response(call(&fixture, "worker", session, &["reserve", message]).await)["status"],
        "settled"
    );
    assert_eq!(
        response(call(&fixture, "worker", session, &["reserve", other_message]).await)["status"],
        "reserved"
    );

    let session = "e5662c04-b0bb-4b54-a133-ec4413b85563";
    let reserved = response(claude(&fixture, session, &["reserve", "msg_first"]).await);
    assert_eq!(reserved["status"], "reserved");
    let id = reserved["receipt"]["id"].as_str().unwrap();
    assert_eq!(
        response(call(&fixture, "worker", session, &["status"]).await)["status"],
        "idle"
    );
    let (ok, _, err) = claude(
        &fixture,
        session,
        &["release", "f107b0fd-b559-4199-a19e-e9b16acc9df5"],
    )
    .await;
    assert!(!ok && err.contains("No matching wake receipt"));
    assert_eq!(
        response(claude(&fixture, session, &["status"]).await),
        json!({"status":"pending", "receipt":reserved["receipt"]})
    );
    for _ in 0..2 {
        assert_eq!(
            response(claude(&fixture, session, &["release", id]).await)["status"],
            "idle"
        );
    }
    let reserved = response(claude(&fixture, session, &["reserve", "msg_first"]).await);
    assert_eq!(reserved["status"], "reserved");
    let new_id = reserved["receipt"]["id"].as_str().unwrap();
    assert_ne!(id, new_id);
    assert_eq!(
        response(claude(&fixture, session, &["settle", new_id]).await)["status"],
        "settled"
    );
    assert_eq!(
        response(claude(&fixture, session, &["release", new_id]).await)["status"],
        "idle"
    );
    assert_eq!(
        response(claude(&fixture, session, &["reserve", "msg_first"]).await)["status"],
        "settled"
    );
    let (ok, _, err) = claude(&fixture, "another-harness", &["status"]).await;
    assert!(!ok && err.contains("exact Claude Code session UUID"));

    let unused = response(dsh(&fixture, session, &["reserve", "msg_first"]).await);
    assert_eq!(unused["status"], "reserved");
    assert_eq!(unused["receipt"]["dispatch_started"], false);
    let unused_id = unused["receipt"]["id"].as_str().unwrap();
    let (ok, _, err) = dsh(&fixture, session, &["settle", unused_id]).await;
    assert!(!ok && err.contains("no recorded dispatch"));
    let (ok, _, err) = dsh(
        &fixture,
        "another-dsh-session",
        &["start-dispatch", unused_id],
    )
    .await;
    assert!(!ok && err.contains("No matching wake receipt"));
    let (ok, _, err) = claude(&fixture, session, &["release-unused", unused_id]).await;
    assert!(!ok && err.contains("action requires DSH"));
    assert_eq!(
        response(dsh(&fixture, session, &["release-unused", unused_id]).await),
        json!({"status":"idle", "receipt":null})
    );
    let (ok, _, err) = dsh(&fixture, session, &["start-dispatch", unused_id]).await;
    assert!(!ok && err.contains("No matching wake receipt"));

    let next = response(dsh(&fixture, session, &["reserve", "msg_first"]).await);
    assert_eq!(next["status"], "reserved");
    let dsh_id = next["receipt"]["id"].as_str().unwrap();
    assert_ne!(dsh_id, unused_id);
    let (ok, _, err) = claude(&fixture, session, &["settle", dsh_id]).await;
    assert!(!ok && err.contains("No matching wake receipt"));
    let started = response(dsh(&fixture, session, &["start-dispatch", dsh_id]).await);
    assert_eq!(started["status"], "started");
    assert_eq!(started["receipt"]["id"], dsh_id);
    assert_eq!(started["receipt"]["dispatch_started"], true);
    let (ok, _, err) = dsh(&fixture, session, &["start-dispatch", dsh_id]).await;
    assert!(!ok && err.contains("no unused reservation"));
    let pending = json!({"status":"pending", "receipt":started["receipt"]});
    assert_eq!(
        response(dsh(&fixture, session, &["release-unused", dsh_id]).await),
        pending
    );
    assert_eq!(response(dsh(&fixture, session, &["status"]).await), pending);
    assert_eq!(
        response(dsh(&fixture, session, &["settle", dsh_id]).await)["status"],
        "settled"
    );
    assert_eq!(
        response(dsh(&fixture, session, &["reserve", "msg_first"]).await)["status"],
        "settled"
    );
    assert_eq!(std::fs::read(directory.join("state.json")).unwrap(), before);
}

struct StopListener<'a> {
    state: &'a std::path::Path,
    server: &'a str,
    role: &'a str,
}

impl Drop for StopListener<'_> {
    fn drop(&mut self) {
        let _ = std::process::Command::new(env!("CARGO_BIN_EXE_rb"))
            .args(["mailbox", "listener", "stop", "--as", self.role])
            .env("REASONBRAID_CLI_STATE", self.state)
            .env("REASONBRAID_SERVER", self.server)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[tokio::test]
async fn connect_saves_an_existing_role_and_reuses_its_verified_server() {
    use axum::body::Body;
    use futures_util::{stream, StreamExt};
    use tokio::{
        sync::broadcast,
        time::{sleep, timeout},
    };

    let fixture = Fixture::new();
    let human = HumanPrincipalId::new().to_string();
    let role = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let requests: Requests = Arc::default();
    let identity_requests = requests.clone();
    let event_requests = requests.clone();
    let (arrivals, _) = broadcast::channel::<Bytes>(4);
    let events = arrivals.clone();
    let identity_response =
        json!({"principal_id":role,"tenant_id":tenant,"name":"myproject-agent"});
    let router = Router::new()
        .route("/v1/messages", get(role_inbox))
        .with_state(requests.clone())
        .route(
            "/v1/messages/events",
            get(move |OriginalUri(uri): OriginalUri, headers: HeaderMap| {
                let arrivals = events.subscribe();
                let requests = event_requests.clone();
                async move {
                    assert_eq!(uri.query(), Some("subscription_checks=true"));
                    requests.lock().await.push((
                        headers[reasonbraid_cli::PRINCIPAL_HEADER]
                            .to_str()
                            .unwrap()
                            .to_owned(),
                        json!("subscribe"),
                    ));
                    let ready =
                        Ok::<_, std::io::Error>(Bytes::from_static(b"event: ready\ndata: {}\n\n"));
                    let changed = stream::unfold(arrivals, |mut arrivals| async move {
                        let event = arrivals.recv().await.ok()?;
                        Some((Ok(event), arrivals))
                    });
                    (
                        [(header::CONTENT_TYPE, "text/event-stream")],
                        Body::from_stream(stream::once(async { ready }).chain(changed)),
                    )
                }
            }),
        )
        .route(
            "/v1/messages/identity",
            get(move |headers: HeaderMap| {
                let requests = identity_requests.clone();
                let data = identity_response.clone();
                async move {
                    requests.lock().await.push((
                        headers[reasonbraid_cli::PRINCIPAL_HEADER]
                            .to_str()
                            .unwrap()
                            .to_owned(),
                        json!("identity"),
                    ));
                    Json(data)
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let original = fixture.0.join("state");
    let _stop_listener = StopListener {
        state: &original,
        server: &base,
        role: "myproject-agent",
    };
    let mut before = StateFile {
        version: 1,
        ..StateFile::default()
    };
    before.principals.insert(
        "alice".into(),
        StoredPrincipal {
            kind: "human".into(),
            id: human,
            tenant: tenant.clone(),
            server: None,
        },
    );
    before.principals.insert(
        "myproject-agent".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.clone(),
            tenant: tenant.clone(),
            server: None,
        },
    );
    before.save(&original).unwrap();
    let previous = std::fs::read(original.join("state.json")).unwrap();
    let input = format!("{role}\n");
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let wrong = format!("{base}/onboarding?tenant_id={}", TenantId::new());

    let recovery_commands: &[&[&str]] = &[
        &[
            "mailbox",
            "listener",
            "start",
            "--as",
            "myproject-agent",
            "--preserve-stop",
        ],
        &[
            "mailbox",
            "listener",
            "supervise",
            "--as",
            "myproject-agent",
            "--detached",
            "--preserve-stop",
        ],
        &[
            "mailbox",
            "listener",
            "reconcile",
            "--as",
            "myproject-agent",
        ],
    ];
    for args in recovery_commands {
        let (ok, out, err) = timeout(
            Duration::from_secs(8),
            rb_with_input(&fixture, Some(&base), args, None),
        )
        .await
        .expect("legacy automatic recovery should refuse before starting a listener");
        assert!(
            !ok && out.is_empty() && err.contains("Verify and save this role's server"),
            "{out}: {err}"
        );
    }
    assert!(requests.lock().await.is_empty());
    assert!(!original.join("listeners").exists());
    assert_eq!(
        std::fs::read(original.join("state.json")).unwrap(),
        previous
    );

    let (ok, help, err) =
        rb_with_input(&fixture, None, &["mailbox", "connect", "--help"], None).await;
    assert!(ok && help.contains("standard input"), "{err}");

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "connect", &wrong],
        Some(&input),
    )
    .await;
    assert!(!ok && out.is_empty() && err.contains("tenant from the onboarding link"));
    assert_eq!(
        std::fs::read(original.join("state.json")).unwrap(),
        previous
    );

    let args = ["mailbox", "connect", &link];
    let (ok, out, err) = rb_with_input(&fixture, None, &args, Some(&input)).await;
    assert!(ok, "{err}");
    assert!(out.contains("Connected myproject-agent") && !out.contains(&role));
    assert!(out.contains("Mailbox listener ready."), "{out}");
    let state = StateFile::load(&original).unwrap();
    assert_eq!(state.version, 3);
    assert_eq!(state.principals["alice"].kind, "human");
    assert_eq!(state.principals["myproject-agent"].id, role);
    assert_eq!(state.principals["myproject-agent"].tenant, tenant);
    assert_eq!(
        state.principals["myproject-agent"].server.as_deref(),
        Some(base.as_str())
    );
    let attached = std::fs::read(original.join("state.json")).unwrap();

    let (ok, out, err) = rb_with_input(&fixture, None, &["mailbox", "inbox"], None).await;
    assert!(ok && out.contains("Can we build now?"), "{err}");
    let (ok, out, err) =
        rb_with_input(&fixture, None, &["mailbox", "inbox", "--as", &role], None).await;
    assert!(ok && out.contains("Can we build now?"), "{err}");
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &[
            "mailbox",
            "inbox",
            "--as",
            &role,
            "--server",
            "http://127.0.0.1:9",
        ],
        None,
    )
    .await;
    assert!(!ok && out.is_empty() && err.contains("This connection uses"));
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "connect", &link, "--as", "alice"],
        Some(&input),
    )
    .await;
    assert!(!ok && out.is_empty() && err.contains("already identifies another connection"));
    let (ok, out, err) = rb_with_input(&fixture, None, &args, Some(&input)).await;
    assert!(
        ok && out.contains("Mailbox listener ready."),
        "{out}: {err}"
    );
    assert_eq!(
        std::fs::read(original.join("state.json")).unwrap(),
        attached
    );

    arrivals
        .send(Bytes::from_static(b"event: mailbox_changed\ndata: {}\n\n"))
        .unwrap();
    timeout(Duration::from_secs(5), async {
        while requests
            .lock()
            .await
            .iter()
            .filter(|(_, event)| *event == "limit=20")
            .count()
            < 4
        {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();

    let stop = async || {
        let (ok, out, err) = rb(&fixture, &base, &["mailbox", "listener", "stop"]).await;
        assert!(
            ok && out.contains("\"stop_requested\":true"),
            "{out}: {err}"
        );
        timeout(Duration::from_secs(5), async {
            loop {
                let (ok, out, err) = rb(&fixture, &base, &["mailbox", "listener", "stop"]).await;
                assert!(ok, "{err}");
                if serde_json::from_str::<Value>(&out).unwrap()["stop_requested"] == false {
                    break;
                }
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
    };
    stop().await;
    let (ok, out, err) = rb_with_input(&fixture, None, &args, Some(&input)).await;
    assert!(
        ok && out.contains("Mailbox listener is stopped."),
        "{out}: {err}"
    );
    let (ok, out, err) = rb(&fixture, &base, &["mailbox", "listener", "start"]).await;
    assert!(
        ok && out.contains("Mailbox listener ready."),
        "{out}: {err}"
    );
    stop().await;

    let mut ambiguous = StateFile::load(&original).unwrap();
    let mut duplicate_role = ambiguous.principals["myproject-agent"].clone();
    duplicate_role.server = Some("http://127.0.0.1:9".into());
    ambiguous
        .principals
        .insert("other-server".into(), duplicate_role);
    ambiguous.save(&original).unwrap();
    let (ok, out, err) =
        rb_with_input(&fixture, None, &["mailbox", "inbox", "--as", &role], None).await;
    assert!(!ok && out.is_empty() && err.contains("more than one server"));
    let requests = requests.lock().await;
    assert!(requests.iter().all(|(principal, _)| principal == &role));
    // Lifetime discovery also reads identity. The ordered subscription and
    // inbox operations still use the saved role and its verified server.
    assert!(
        requests
            .iter()
            .filter(|(_, event)| *event == "identity")
            .count()
            >= 5
    );
    assert_eq!(
        requests
            .iter()
            .map(|(_, event)| event.as_str().unwrap())
            .filter(|event| *event != "identity")
            .collect::<Vec<_>>(),
        [
            "subscribe",
            "limit=20",
            "limit=20",
            "limit=20",
            "limit=20",
            "subscribe",
            "limit=20"
        ]
    );
    server.abort();
    let _ = server.await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn host_connect_binds_the_first_claude_owner_and_preserves_revocation() {
    use axum::response::sse::{Event, Sse};
    use futures_util::{stream, StreamExt};
    use reasonbraid_core::UtcTimestamp;
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let relative = |name| fixture.0.strip_prefix(root).unwrap().join(name);
    let state_dir = fixture.0.join("state");
    let role = AgentRoleId::new();
    let tenant = TenantId::new();
    let session = uuid::Uuid::now_v7().to_string();
    let router = Router::new()
        .route("/v1/enrollments", post(move |Json(body): Json<Value>| async move {
            assert_eq!(body["name"], "host-claude");
            assert_eq!(body["tenant_id"], json!(tenant));
            Json(json!({"kind":"role", "name":"host-claude", "tenant_id":tenant, "principal_id":role}))
        }))
        .route("/v1/messages", get(move |headers: HeaderMap| async move {
            assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
            Json(json!({"next":null, "messages":[]}))
        }))
        .route("/v1/messages/events", get(move |headers: HeaderMap| async move {
            assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
            let ready = Ok::<_, std::convert::Infallible>(Event::default().event("ready").data("{}"));
            Sse::new(stream::once(async { ready }).chain(stream::pending()))
        }));
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(socket, router).await.unwrap() });
    let _stop_listener = StopListener {
        state: &state_dir,
        server: &base,
        role: "host-claude",
    };

    let write_private = |name, contents: &str, mode| {
        let path = root.join(relative(name));
        std::fs::write(&path, contents).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    for name in ["config", "other-config"] {
        let directory = root.join(relative(name));
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    write_private(
        "claude",
        "#!/bin/sh\nprintf '%s\\n' \"$1\" \"$2\"\n/bin/sleep 1\n",
        0o700,
    );
    let now = UtcTimestamp::now();
    write_private(
        "grant.json",
        &json!({
            "role":"host-claude", "session":session, "senders":[AgentRoleId::new()],
            "kinds":["question", "reply"], "since":now.checked_add_millis(-5_000).unwrap(),
            "expiresAt":now.checked_add_millis(300_000).unwrap(),
        })
        .to_string(),
        0o600,
    );
    write_private(
        "onboarding.json",
        &json!({
            "server":base, "tenant_id":tenant, "role":"host-claude",
            "grant":relative("grant.json"), "config_dir":relative("config"),
        })
        .to_string(),
        0o600,
    );

    let path = std::env::join_paths(std::iter::once(fixture.0.clone()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let invoke = async |args: &[&str]| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .current_dir(root)
            .env("PATH", &path)
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env(
                "REASONBRAID_CLAUDE_ONBOARDING_PROFILE",
                relative("onboarding.json"),
            )
            .env_remove("REASONBRAID_CODEX_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_KIMI_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_SERVER");
        run_rb(command, args, None).await
    };
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let connect = ["mailbox", "connect", &link, "--enroll", "host-claude"];
    let (ok, out, err) = invoke(&connect).await;
    assert!(
        ok && out.contains("Saved the host Claude Code wake grant"),
        "{out}: {err}"
    );
    let status = async || {
        let (ok, out, err) =
            invoke(&["mailbox", "listener", "status", "--stream", "--harness"]).await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let waiting = status().await;
    assert_eq!(waiting["stream"], "ready");
    assert_eq!(waiting["claude_wake"]["state"], "awaiting_owner");
    assert!(waiting["claude_terminal"].is_null());
    assert_expected_native_pairing(&fixture, "host-claude", "claude", &session).await;

    let wrong = relative("other-config");
    let (ok, out, err) = invoke(&[
        "mailbox",
        "listener",
        "claude-terminal",
        "--config-dir",
        wrong.to_str().unwrap(),
    ])
    .await;
    assert!(
        !ok && out.is_empty() && err.contains("bound during enrollment"),
        "{out}: {err}"
    );
    let config = relative("config");
    let (ok, out, err) = invoke(&[
        "mailbox",
        "listener",
        "claude-terminal",
        "--config-dir",
        config.to_str().unwrap(),
    ])
    .await;
    assert!(ok, "{out}: {err}");
    assert_eq!(out, format!("--session-id\n{session}\n"));
    assert_eq!(status().await["claude_terminal"]["session_id"], session);

    std::fs::remove_file(root.join(relative("grant.json"))).unwrap();
    let (ok, out, err) = invoke(&connect).await;
    assert!(
        ok && out.contains("Kept the current Claude Code wake grant"),
        "{out}: {err}"
    );
    let revoked = status().await;
    assert_eq!(revoked["claude_wake"]["state"], "inactive");
    assert_eq!(revoked["claude_wake"]["hold_reason"], "grant_unavailable");
    write_private("grant.json", "{", 0o600);
    let malformed = status().await;
    assert_eq!(malformed["stream"], "ready");
    assert_eq!(malformed["claude_wake"]["state"], "unavailable");
    assert_eq!(malformed["claude_wake"]["hold_reason"], "grant_unavailable");
    assert_eq!(malformed["claude_terminal"]["session_id"], session);
    server.abort();
    let _ = server.await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn host_connect_installs_a_codex_grant_and_preserves_a_pause() {
    use axum::response::sse::{Event, Sse};
    use futures_util::{stream, StreamExt};
    use reasonbraid_core::UtcTimestamp;
    use std::{os::unix::fs::PermissionsExt, time::Duration};

    let fixture = Fixture::new();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let state_dir = fixture.0.join("state");
    let profile_path = fixture.0.join("codex-profile.json");
    let role = AgentRoleId::new();
    let tenant = TenantId::new();
    let thread = uuid::Uuid::now_v7().to_string();
    let enrollments = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let enroll_requests = enrollments.clone();
    let router = Router::new()
        .route(
            "/v1/enrollments",
            post(move |Json(body): Json<Value>| {
                assert_eq!(body["name"], "host-codex");
                assert_eq!(body["tenant_id"], json!(tenant));
                let count = enroll_requests.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                async move {
                    Json(json!({
                        "kind":"role", "name":"host-codex", "tenant_id":tenant,
                        "principal_id":role, "replayed":count != 0,
                    }))
                }
            }),
        )
        .route(
            "/v1/messages/identity",
            get(move |headers: HeaderMap| async move {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                Json(json!({"principal_id":role, "tenant_id":tenant, "name":"host-codex"}))
            }),
        )
        .route(
            "/v1/messages",
            get(move |headers: HeaderMap| async move {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                Json(json!({"next":null, "messages":[]}))
            }),
        )
        .route(
            "/v1/messages/events",
            get(move |headers: HeaderMap| async move {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                let ready =
                    Ok::<_, std::convert::Infallible>(Event::default().event("ready").data("{}"));
                Sse::new(stream::once(async { ready }).chain(stream::pending()))
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let _stop_listener = StopListener {
        state: &state_dir,
        server: &base,
        role: "host-codex",
    };
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let args = ["mailbox", "connect", &link, "--enroll", "host-codex"];
    let invoke = async |args: &[&str], with_profile: bool| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env_remove("REASONBRAID_CODEX_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_CLAUDE_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_DSH_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_KIMI_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_PI_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_SERVER");
        if with_profile {
            command.env(
                "REASONBRAID_CODEX_ONBOARDING_PROFILE",
                profile_path.strip_prefix(root).unwrap(),
            );
        }
        run_rb(command, args, None).await
    };
    let now = UtcTimestamp::now();
    let mut profile = json!({
        "server":base, "tenant_id":TenantId::new(), "role":"host-codex",
        "grant":{
            "pairing":{"workspace":".", "socket":fixture.0.join("codex.sock").strip_prefix(root).unwrap(), "thread_id":thread},
            "senders":[AgentRoleId::new()], "kinds":["question", "reply"],
            "since":now.checked_add_millis(-5_000).unwrap(),
            "expires_at":now.checked_add_millis(300_000).unwrap(),
        },
    });
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    std::fs::set_permissions(&profile_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let (ok, out, err) = invoke(&args, true).await;
    assert!(
        !ok && out.is_empty() && err.contains("different mailbox enrollment"),
        "{out}: {err}"
    );
    assert_eq!(enrollments.load(std::sync::atomic::Ordering::Relaxed), 0);

    profile["tenant_id"] = json!(tenant);
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    let status = async || {
        let (ok, out, err) = rb(
            &fixture,
            &base,
            &["mailbox", "listener", "status", "--stream", "--harness"],
        )
        .await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let (ok, out, err) = invoke(&args, true).await;
    assert!(
        ok && out.contains("Saved the host Codex wake grant"),
        "{out}: {err}"
    );
    assert_eq!(
        StateFile::load(&state_dir).unwrap().principals["host-codex"].id,
        role.to_string()
    );
    let current = status().await;
    assert_eq!(current["stream"], "ready");
    assert_eq!(current["codex_wake"]["state"], "watching");

    assert_expected_native_pairing(&fixture, "host-codex", "codex", &thread).await;
    let mut pause = profile["grant"].clone();
    pause["paused"] = json!(true);
    pause["pairing"]["role_id"] = json!(role);
    pause["pairing"]["workspace"] = json!(root);
    pause["pairing"]["socket"] = json!(fixture.0.join("codex.sock"));
    let (ok, out, err) = rb_with_input(
        &fixture,
        Some(&base),
        &["mailbox", "wake", "codex-configure"],
        Some(&pause.to_string()),
    )
    .await;
    assert!(ok, "{out}: {err}");
    let (ok, out, err) = invoke(&args, true).await;
    assert!(
        ok && out.contains("Kept the current Codex wake grant"),
        "{out}: {err}"
    );
    assert_eq!(status().await["codex_wake"]["state"], "inactive");

    let mut save_only = args.to_vec();
    save_only.push("--save-only");
    std::fs::write(&profile_path, "unused host profile").unwrap();
    let (ok, out, err) = invoke(&save_only, true).await;
    assert!(ok && !out.contains("Codex wake"), "{out}: {err}");
    assert_eq!(status().await["codex_wake"]["state"], "inactive");
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    let (ok, _, err) = invoke(&["mailbox", "listener", "stop"], false).await;
    assert!(ok, "{err}");
    tokio::time::timeout(Duration::from_secs(5), async {
        while status().await["owned"] == true {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the original listener did not stop");
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let current = status().await;
            if current["stream"] == "ready" && current["automatic_wake"] == "preserved" {
                assert_eq!(current["codex_wake"]["state"], "inactive");
                assert_eq!(current["codex_wake"]["hold_reason"], "paused");
                break;
            }
            if current["owned"] == false {
                let (ok, out, err) = invoke(&["mailbox", "listener", "start"], false).await;
                assert!(ok, "{out}: {err}");
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("a replacement listener did not discover the retained wake profile");
    assert_eq!(enrollments.load(std::sync::atomic::Ordering::Relaxed), 3);
    server.abort();
    let _ = server.await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn listener_migrates_an_originless_role_using_verified_saved_identity() {
    let fixture = Fixture::new();
    let state_dir = fixture.0.join("state");
    let role = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let alias = "legacy mailbox";
    let mut before = StateFile {
        version: 1,
        ..StateFile::default()
    };
    before.principals.insert(
        alias.into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.clone(),
            tenant: tenant.clone(),
            server: None,
        },
    );
    before.principals.insert(
        "unrelated".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: AgentRoleId::new().to_string(),
            tenant: tenant.clone(),
            server: None,
        },
    );
    before.save(&state_dir).unwrap();
    let state_file = state_dir.join("state.json");
    let original = std::fs::read(&state_file).unwrap();

    let requests = Arc::new(Mutex::new(Vec::new()));
    let identity_requests = requests.clone();
    let expected_role = role.clone();
    let expected_tenant = tenant.clone();
    let router = Router::new().route(
        "/v1/messages/identity",
        get(move |headers: HeaderMap| {
            let requests = identity_requests.clone();
            let role = expected_role.clone();
            let tenant = expected_tenant.clone();
            async move {
                let mut requests = requests.lock().await;
                requests.push(
                    headers[reasonbraid_cli::PRINCIPAL_HEADER]
                        .to_str()
                        .unwrap()
                        .to_owned(),
                );
                let principal_id = if requests.len() == 1 {
                    AgentRoleId::new().to_string()
                } else {
                    role
                };
                Json(json!({"principal_id":principal_id, "tenant_id":tenant, "name":"enrolled-peer"}))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    let migrate = async |link: &str| {
        rb_with_input(
            &fixture,
            None,
            &["mailbox", "listener", "migrate-origin", link, "--as", alias],
            None,
        )
        .await
    };
    let wrong_tenant = format!("{base}/onboarding?tenant_id={}", TenantId::new());
    let (ok, out, err) = migrate(&wrong_tenant).await;
    assert!(
        !ok && out.is_empty() && err.contains("saved mailbox role's tenant"),
        "{err}"
    );
    assert!(requests.lock().await.is_empty());

    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let (ok, out, err) = migrate(&link).await;
    assert!(
        !ok && out.is_empty() && err.contains("did not verify the saved mailbox role"),
        "{err}"
    );
    assert_eq!(std::fs::read(&state_file).unwrap(), original);

    let (ok, out, err) = migrate(&link).await;
    assert!(
        ok && out.contains(alias) && !out.contains(&role),
        "{out}: {err}"
    );
    let migrated = StateFile::load(&state_dir).unwrap();
    assert_eq!(
        migrated.principals[alias].server.as_deref(),
        Some(base.as_str())
    );
    assert_eq!(migrated.principals[alias].id, role);
    assert_eq!(migrated.principals[alias].tenant, tenant);
    assert_eq!(
        migrated.principals["unrelated"].id,
        before.principals["unrelated"].id
    );
    assert!(migrated.principals["unrelated"].server.is_none());
    assert!(!migrated.principals.contains_key("enrolled-peer"));

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "listener", "saved-roles"],
        None,
    )
    .await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"roles":[alias]})
    );

    let recorded = std::fs::read(&state_file).unwrap();
    let (ok, _, err) = migrate(&link).await;
    assert!(ok, "{err}");
    let wrong_origin = format!("http://127.0.0.1:9/onboarding?tenant_id={tenant}");
    let (ok, out, err) = migrate(&wrong_origin).await;
    assert!(
        !ok && out.is_empty() && err.contains("another connection"),
        "{err}"
    );
    assert_eq!(*requests.lock().await, [role.clone(), role]);
    assert_eq!(std::fs::read(&state_file).unwrap(), recorded);
    assert!(!state_dir.join("listeners").exists());
    server.abort();
    let _ = server.await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn listener_reconcile_uses_the_canonical_role_and_preserves_a_stop() {
    use axum::response::sse::{Event, Sse};
    use futures_util::{stream, StreamExt};
    use reasonbraid_core::UtcTimestamp;
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let state_dir = fixture.0.join("state");
    let profile_path = fixture.0.join("host-profile.json");
    let role = AgentRoleId::new();
    let tenant = TenantId::new();
    let alias = "existing-peer";
    let canonical = "host-codex";
    let router = Router::new()
        .route(
            "/v1/messages/identity",
            get(move |headers: HeaderMap| async move {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                Json(json!({"principal_id":role, "tenant_id":tenant, "name":canonical}))
            }),
        )
        .route(
            "/v1/messages",
            get(move |headers: HeaderMap| async move {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                Json(json!({"next":null, "messages":[]}))
            }),
        )
        .route(
            "/v1/messages/events",
            get(move |headers: HeaderMap| async move {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                let ready =
                    Ok::<_, std::convert::Infallible>(Event::default().event("ready").data("{}"));
                Sse::new(stream::once(async { ready }).chain(stream::pending()))
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let _stop_listener = StopListener {
        state: &state_dir,
        server: &base,
        role: alias,
    };
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let (ok, out, err) = rb_with_input(
        &fixture,
        Some(&base),
        &["mailbox", "connect", &link, "--as", alias],
        Some(&role.to_string()),
    )
    .await;
    assert!(ok && out.contains("Mailbox listener ready"), "{out}: {err}");
    let snapshot = std::fs::read(state_dir.join("state.json")).unwrap();
    let status = async || {
        let (ok, out, err) = rb(
            &fixture,
            &base,
            &[
                "mailbox",
                "listener",
                "status",
                "--stream",
                "--harness",
                "--owner",
                "--as",
                alias,
            ],
        )
        .await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let initial = status().await;
    assert_eq!(initial["stream"], "ready");
    assert!(initial.get("codex_wake").is_none());
    let now = UtcTimestamp::now();
    let mut profile = json!({
        "server":base, "tenant_id":tenant, "role":alias,
        "grant":{
            "pairing":{
                "thread_id":uuid::Uuid::now_v7().to_string(), "workspace":".",
                "socket":fixture.0.join("codex.sock").strip_prefix(root).unwrap(),
            },
            "senders":[AgentRoleId::new()], "kinds":["question", "reply"],
            "since":now.checked_add_millis(-5_000).unwrap(),
            "expires_at":now.checked_add_millis(300_000).unwrap(),
        },
    });
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    std::fs::set_permissions(&profile_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let reconcile = async || {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env(
                "REASONBRAID_CODEX_ONBOARDING_PROFILE",
                profile_path.strip_prefix(root).unwrap(),
            )
            .env_remove("REASONBRAID_CLAUDE_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_DSH_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_KIMI_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_PI_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_SERVER");
        run_rb(
            command,
            &["mailbox", "listener", "reconcile", "--as", alias],
            None,
        )
        .await
    };
    let (ok, _, err) = reconcile().await;
    assert!(!ok && err.contains("different mailbox enrollment"), "{err}");
    let declined = status().await;
    assert_eq!(declined["stream"], initial["stream"]);
    assert_eq!(declined["owner"], initial["owner"]);
    assert!(declined.get("codex_wake").is_none());

    profile["role"] = json!(canonical);
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    let (ok, out, err) = reconcile().await;
    assert!(
        ok && out.contains("Saved the host Codex wake grant"),
        "{out}: {err}"
    );
    let active = status().await;
    assert_eq!(active["stream"], "ready");
    assert_eq!(active["owner"], initial["owner"]);
    assert_eq!(active["codex_wake"]["state"], "watching");
    assert_ne!(active["automatic_wake"], "profile_required");

    let mut pause = profile["grant"].clone();
    pause["paused"] = json!(true);
    pause["pairing"]["role_id"] = json!(role);
    pause["pairing"]["workspace"] = json!(root);
    pause["pairing"]["socket"] = json!(fixture.0.join("codex.sock"));
    let (ok, _, err) = rb_with_input(
        &fixture,
        Some(&base),
        &["mailbox", "wake", "codex-configure", "--as", alias],
        Some(&pause.to_string()),
    )
    .await;
    assert!(ok, "{err}");
    let (ok, _, err) = rb(
        &fixture,
        &base,
        &["mailbox", "listener", "stop", "--as", alias],
    )
    .await;
    assert!(ok, "{err}");
    let (ok, out, err) = reconcile().await;
    assert!(
        ok && out.contains("Kept the current Codex wake grant")
            && out.contains("listener is stopped"),
        "{out}: {err}"
    );
    assert_eq!(status().await["codex_wake"]["state"], "inactive");

    let relative_profile = profile_path.strip_prefix(root).unwrap();
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
    command
        .env("REASONBRAID_CLI_STATE", &state_dir)
        .env("REASONBRAID_CODEX_ONBOARDING_PROFILE", relative_profile)
        .env_remove("REASONBRAID_CLAUDE_ONBOARDING_PROFILE")
        .env_remove("REASONBRAID_DSH_ONBOARDING_PROFILE")
        .env_remove("REASONBRAID_KIMI_ONBOARDING_PROFILE")
        .env_remove("REASONBRAID_PI_ONBOARDING_PROFILE")
        .env_remove("REASONBRAID_SERVER");
    let (ok, out, err) = run_rb(
        command,
        &["mailbox", "connect", &link, "--as", alias],
        Some(&role.to_string()),
    )
    .await;
    assert!(
        ok && out.contains("Saved the host wake profile for the managed listener")
            && out.contains("listener is stopped"),
        "{out}: {err}"
    );
    let saved_profile = state_dir
        .join("listeners")
        .join(initial["owner"]["binding"].as_str().unwrap())
        .join("host-wake-source/state.json");
    assert_eq!(
        serde_json::from_slice::<Value>(&std::fs::read(saved_profile).unwrap()).unwrap(),
        json!({"harness":"codex", "path":relative_profile})
    );
    assert_eq!(
        std::fs::read(state_dir.join("state.json")).unwrap(),
        snapshot
    );
    server.abort();
    let _ = server.await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn listener_automatically_reconciles_an_existing_role_without_blocking_its_stream() {
    check_automatic_listener_reconciliation(true).await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn listener_discovers_a_saved_profile_after_the_worker_starts() {
    check_automatic_listener_reconciliation(false).await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
async fn check_automatic_listener_reconciliation(use_environment: bool) {
    use axum::response::sse::{Event, Sse};
    use futures_util::{stream, StreamExt};
    use reasonbraid_core::UtcTimestamp;
    use std::{
        os::unix::fs::PermissionsExt,
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };
    use tokio::{
        sync::watch,
        time::{timeout, Instant},
    };

    let fixture = Fixture::new();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let state_dir = fixture.0.join("state");
    let profile_path = fixture.0.join("host-profile.json");
    let role = AgentRoleId::new();
    let tenant = TenantId::new();
    let alias = "existing-peer";
    let canonical = "host-codex";
    let (release_identity, identity_allowed) = watch::channel(false);
    let subscriptions = Arc::new(AtomicUsize::new(0));
    let subscribed = Arc::clone(&subscriptions);
    let router = Router::new()
        .route(
            "/v1/messages/identity",
            get(move |headers: HeaderMap| {
                let mut identity_allowed = identity_allowed.clone();
                async move {
                    assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                    identity_allowed.wait_for(|allowed| *allowed).await.unwrap();
                    Json(json!({"principal_id":role, "tenant_id":tenant, "name":canonical}))
                }
            }),
        )
        .route(
            "/v1/messages",
            get(|| async { Json(json!({"next":null, "messages":[]})) }),
        )
        .route(
            "/v1/messages/events",
            get(move |headers: HeaderMap| {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                subscribed.fetch_add(1, Ordering::Relaxed);
                async move {
                    let ready = Ok::<_, std::convert::Infallible>(
                        Event::default().event("ready").data("{}"),
                    );
                    let cadence = Duration::from_secs(10);
                    let ticks = tokio::time::interval_at(Instant::now() + cadence, cadence);
                    let heartbeats = stream::unfold(ticks, |mut ticks| async move {
                        ticks.tick().await;
                        let event = Event::default().event("heartbeat").data("{}");
                        Some((Ok(event), ticks))
                    });
                    Sse::new(stream::once(async { ready }).chain(heartbeats))
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let _stop_listener = StopListener {
        state: &state_dir,
        server: &base,
        role: alias,
    };
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        alias.into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.to_string(),
            tenant: tenant.to_string(),
            server: Some(base.clone()),
        },
    );
    state.save(&state_dir).unwrap();
    let snapshot = std::fs::read(state_dir.join("state.json")).unwrap();
    let now = UtcTimestamp::now();
    let profile = json!({
        "server":base, "tenant_id":tenant, "role":canonical,
        "grant":{
            "pairing":{
                "thread_id":uuid::Uuid::now_v7().to_string(), "workspace":".",
                "socket":fixture.0.join("codex.sock").strip_prefix(root).unwrap(),
            },
            "senders":[AgentRoleId::new()], "kinds":["question", "reply"],
            "since":now.checked_add_millis(-5_000).unwrap(),
            "expires_at":now.checked_add_millis(300_000).unwrap(),
        },
    });
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    std::fs::set_permissions(&profile_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let relative_profile = profile_path.strip_prefix(root).unwrap();
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
    command
        .env("REASONBRAID_CLI_STATE", &state_dir)
        .env_remove("REASONBRAID_CODEX_ONBOARDING_PROFILE")
        .env_remove("REASONBRAID_CLAUDE_ONBOARDING_PROFILE")
        .env_remove("REASONBRAID_DSH_ONBOARDING_PROFILE")
        .env_remove("REASONBRAID_KIMI_ONBOARDING_PROFILE")
        .env_remove("REASONBRAID_PI_ONBOARDING_PROFILE")
        .env_remove("REASONBRAID_SERVER");
    if use_environment {
        command.env("REASONBRAID_CODEX_ONBOARDING_PROFILE", relative_profile);
    }
    let (ok, out, err) = run_rb(
        command,
        &["mailbox", "listener", "start", "--as", alias],
        None,
    )
    .await;
    assert!(ok && out.contains("Mailbox listener ready"), "{out}: {err}");
    let status = async || {
        let (ok, out, err) = rb(
            &fixture,
            &base,
            &[
                "mailbox",
                "listener",
                "status",
                "--stream",
                "--harness",
                "--owner",
                "--as",
                alias,
            ],
        )
        .await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let profile_wait = if use_environment {
        Duration::from_secs(5)
    } else {
        let before = timeout(Duration::from_secs(5), async {
            loop {
                let report = status().await;
                if report["automatic_wake"] == "profile_required" {
                    break report;
                }
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        })
        .await
        .expect("the worker did not report its missing host wake profile");
        assert_eq!(before["stream"], "ready");
        let (ok, out, err) = rb(
            &fixture,
            &base,
            &[
                "mailbox",
                "listener",
                "save-wake-profile",
                "--harness",
                "codex",
                "--profile",
                relative_profile.to_str().unwrap(),
                "--as",
                alias,
            ],
        )
        .await;
        assert!(
            ok && out.contains("Saved the host wake profile location"),
            "{out}: {err}"
        );
        assert_eq!(status().await["owner"], before["owner"]);
        Duration::from_secs(40)
    };
    let verifying = timeout(profile_wait, async {
        loop {
            let report = status().await;
            if report["automatic_wake"] == "verifying" {
                break report;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .expect("the worker did not report profile verification while identity was held");
    assert_eq!(verifying["stream"], "ready");
    assert_eq!(verifying["instance_attachment"], "unconfirmed");
    assert!(verifying.get("codex_wake").is_none());
    release_identity.send_replace(true);
    let installed = timeout(Duration::from_secs(5), async {
        loop {
            let report = status().await;
            if report["automatic_wake"] == "installed"
                && report["instance_attachment"] == "independent"
            {
                break report;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .expect("the worker did not reconcile the host profile and confirm its lifetime");
    assert_eq!(installed["stream"], "ready");
    assert_eq!(installed["owner"], verifying["owner"]);
    assert_eq!(installed["codex_wake"]["state"], "watching");
    assert_eq!(subscriptions.load(Ordering::Relaxed), 1);
    assert_eq!(
        std::fs::read(state_dir.join("state.json")).unwrap(),
        snapshot
    );
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn host_connect_enrolls_and_reuses_the_listener() {
    use axum::response::sse::{Event, Sse};
    use futures_util::{stream, StreamExt};

    let fixture = Fixture::new();
    let state_dir = fixture.0.join("state");
    let role = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let requests: Requests = Arc::default();
    let enrollments = requests.clone();
    let subscriptions = requests.clone();
    let identity = json!({
        "kind": "role", "name": "host-peer", "tenant_id": tenant, "principal_id": role,
    });
    let router = Router::new()
        .route("/v1/messages", get(role_inbox))
        .with_state(requests.clone())
        .route(
            "/v1/enrollments",
            post(move |Json(body): Json<Value>| {
                let requests = enrollments.clone();
                let mut identity = identity.clone();
                async move {
                    let mut requests = requests.lock().await;
                    identity["replayed"] = json!(requests.iter().any(|(op, _)| op == "enroll"));
                    requests.push(("enroll".into(), body));
                    Json(identity)
                }
            }),
        )
        .route(
            "/v1/messages/events",
            get(move |headers: HeaderMap| {
                let requests = subscriptions.clone();
                async move {
                    let role = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                    requests
                        .lock()
                        .await
                        .push((role.into(), json!("subscribe")));
                    let ready = Ok::<_, std::convert::Infallible>(
                        Event::default().event("ready").data("{}"),
                    );
                    Sse::new(stream::once(async { ready }).chain(stream::pending()))
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let _stop_listener = StopListener {
        state: &state_dir,
        server: &base,
        role: "host-peer",
    };
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let args = [
        "mailbox",
        "connect",
        &link,
        "--enroll",
        "host-peer",
        "--kimi-session",
        "session_fixture",
    ];
    let launch = uuid::Uuid::now_v7();
    let other_launch = uuid::Uuid::now_v7();
    let invoke = async |owner: Option<uuid::Uuid>, args: &[&str], input: Option<&str>| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env_remove("REASONBRAID_SERVER");
        if let Some(owner) = owner {
            command.env("REASONBRAID_KIMI_LAUNCH_ID", owner.to_string());
        } else {
            command.env_remove("REASONBRAID_KIMI_LAUNCH_ID");
        }
        run_rb(command, args, input).await
    };

    let (ok, out, err) = invoke(None, &args, None).await;
    assert!(!ok && out.is_empty() && err.contains("REASONBRAID_KIMI_LAUNCH_ID"));
    assert!(requests.lock().await.is_empty());
    for _ in 0..2 {
        let (ok, out, err) = invoke(Some(launch), &args, None).await;
        assert!(
            ok && out.contains("Mailbox listener ready."),
            "{out}: {err}"
        );
        assert!(!out.contains(&role));
    }
    let saved = StateFile::load(&state_dir).unwrap();
    assert_eq!(saved.principals["host-peer"].id, role);
    assert_eq!(
        saved.principals["host-peer"].server.as_deref(),
        Some(base.as_str())
    );
    assert_eq!(saved.principals["host-peer"].tenant, tenant);

    let status = async || {
        let (ok, out, err) = rb(
            &fixture,
            &base,
            &["mailbox", "listener", "status", "--stream", "--harness"],
        )
        .await;
        assert!(ok, "{err}");
        assert!(!out.contains("private-fixture-text") && !out.contains("session_fixture"));
        let status: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(status["stream"], "ready");
        status["harness"].clone()
    };
    let emit_hook =
        async |owner, event: &str, session_id: &str, client_type: &str, turn_id: Option<u64>| {
            let input = json!({
                "hook_event_name": event,
                "client_type": client_type,
                "session_id": session_id,
                "cwd": std::env::current_dir().unwrap(),
                "turn_id": turn_id,
                "finish_reason": "completed",
                "response_text": "private-fixture-text",
            })
            .to_string();
            let (ok, out, err) =
                invoke(owner, &["mailbox", "listener", "kimi-hook"], Some(&input)).await;
            assert!(ok && out.is_empty() && err.is_empty(), "{out}: {err}");
        };
    let hook = async |event: &str, session_id: &str, client_type: &str, turn_id: Option<u64>| {
        emit_hook(Some(launch), event, session_id, client_type, turn_id).await;
    };
    assert_eq!(status().await["reason"], "awaiting_hook");
    hook("SessionStart", "session_unpaired", "kimi_code_cli", None).await;
    hook("SessionStart", "session_fixture", "kimi_code_web", None).await;
    assert_eq!(status().await["reason"], "awaiting_hook");
    hook("SessionStart", "session_fixture", "kimi_code_cli", None).await;
    assert_eq!(status().await["state"], "starting");
    hook("TurnStarted", "session_fixture", "kimi_code_cli", Some(0)).await;
    assert_eq!(status().await["state"], "running");
    emit_hook(
        Some(other_launch),
        "SessionEnd",
        "session_fixture",
        "kimi_code_cli",
        None,
    )
    .await;
    emit_hook(None, "SessionEnd", "session_fixture", "kimi_code_cli", None).await;
    assert_eq!(status().await["state"], "running");
    hook("Stop", "session_fixture", "kimi_code_cli", Some(0)).await;
    let idle = status().await;
    assert_eq!(idle["state"], "idle");
    assert!(idle["observed_at"].is_string());
    hook("TurnStarted", "session_fixture", "kimi_code_cli", Some(0)).await;
    hook("SessionHeartbeat", "session_fixture", "kimi_code_cli", None).await;
    assert_eq!(status().await["observed_at"], idle["observed_at"]);
    hook("TurnStarted", "session_fixture", "kimi_code_cli", Some(1)).await;
    hook("Stop", "session_fixture", "kimi_code_cli", Some(0)).await;
    assert_eq!(status().await["state"], "running");
    hook("StopFailure", "session_unpaired", "kimi_code_cli", Some(1)).await;
    emit_hook(
        Some(other_launch),
        "StopFailure",
        "session_fixture",
        "kimi_code_cli",
        Some(1),
    )
    .await;
    assert!(status().await.get("last_failure").is_none());

    hook("StopFailure", "session_fixture", "kimi_code_cli", None).await;
    let failed = status().await;
    assert_eq!(failed["state"], "failed");
    assert_eq!(failed["last_failure"]["source"], "StopFailure");
    assert!(failed["last_failure"].get("turn_id").is_none());
    assert!(failed["last_failure"]["observed_at"].is_string());

    hook("StopFailure", "session_fixture", "kimi_code_cli", Some(1)).await;
    let identified = status().await["last_failure"].clone();
    assert_eq!(identified["turn_id"], 1);
    hook("StopFailure", "session_fixture", "kimi_code_cli", Some(1)).await;
    assert_eq!(status().await["last_failure"], identified);
    hook("TurnStarted", "session_fixture", "kimi_code_cli", Some(2)).await;
    hook("StopFailure", "session_fixture", "kimi_code_cli", Some(0)).await;
    assert_eq!(status().await["state"], "running");
    assert_eq!(status().await["last_failure"], identified);

    let binding = std::fs::read_dir(state_dir.join("listeners"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let state_path = binding.join("kimi-cli-observation/state.json");
    let mut observation: Value =
        serde_json::from_slice(&std::fs::read(&state_path).unwrap()).unwrap();
    observation["last_signal_at"] = json!(reasonbraid_core::UtcTimestamp::now()
        .checked_sub_duration(Duration::from_secs(151))
        .unwrap());
    std::fs::write(state_path, observation.to_string()).unwrap();
    let stale = status().await;
    assert_eq!(stale["reason"], "stale");
    assert_eq!(stale["last_failure"], identified);

    hook("Interrupt", "session_fixture", "kimi_code_cli", Some(2)).await;
    assert_eq!(status().await["state"], "interrupted");
    hook("SessionEnd", "session_fixture", "kimi_code_cli", None).await;
    let closed = status().await;
    assert_eq!(closed["state"], "closed");
    assert_eq!(closed["last_failure"], identified);

    let wrong = format!("{base}/onboarding?tenant_id={}", TenantId::new());
    let (ok, out, err) = invoke(
        Some(launch),
        &["mailbox", "connect", &wrong, "--enroll", "host-peer"],
        None,
    )
    .await;
    assert!(!ok && out.is_empty() && err.contains("already identifies another connection"));
    let body =
        json!({"kind":"role","name":"host-peer","tenant_id":tenant,"actions":["message_send"]});
    assert_eq!(
        *requests.lock().await,
        [
            ("enroll".into(), body.clone()),
            (role.clone(), json!("subscribe")),
            (role, json!("limit=20")),
            ("enroll".into(), body),
        ]
    );

    let (ok, out, err) = invoke(Some(other_launch), &args, None).await;
    assert!(
        ok && out.contains("Mailbox listener ready."),
        "{out}: {err}"
    );
    hook("SessionStart", "session_fixture", "kimi_code_cli", None).await;
    assert_eq!(status().await["reason"], "awaiting_hook");
    emit_hook(
        Some(other_launch),
        "SessionStart",
        "session_fixture",
        "kimi_code_cli",
        None,
    )
    .await;
    assert_eq!(status().await["state"], "starting");

    let (ok, out, err) = rb(&fixture, &base, &["mailbox", "listener", "stop"]).await;
    assert!(
        ok && out.contains("\"stop_requested\":true"),
        "{out}: {err}"
    );
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let (ok, out, err) = rb(&fixture, &base, &["mailbox", "listener", "stop"]).await;
            assert!(ok, "{err}");
            if serde_json::from_str::<Value>(&out).unwrap()["stop_requested"] == false {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    server.abort();
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn host_connect_binds_only_the_exact_private_dsh_profile() {
    use axum::response::sse::{Event, Sse};
    use futures_util::{stream, StreamExt};
    use reasonbraid_core::UtcTimestamp;
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let relative = |name| fixture.0.strip_prefix(root).unwrap().join(name);
    let state_dir = fixture.0.join("state");
    let role = AgentRoleId::new();
    let tenant = TenantId::new();
    let session = "fixture-dsh-session";
    let router = Router::new()
        .route("/v1/enrollments", post(move |Json(body): Json<Value>| async move {
            assert_eq!(body["name"], "host-dsh");
            assert_eq!(body["tenant_id"], json!(tenant));
            Json(json!({"kind":"role", "name":"host-dsh", "tenant_id":tenant, "principal_id":role}))
        }))
        .route("/v1/messages", get(move |headers: HeaderMap| async move {
            assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
            Json(json!({"next":null, "messages":[{"message_id":"dsh-launch-fixture"}]}))
        }))
        .route("/v1/messages/events", get(move |headers: HeaderMap| async move {
            assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
            let ready = Ok::<_, std::convert::Infallible>(Event::default().event("ready").data("{}"));
            Sse::new(stream::once(async { ready }).chain(stream::pending()))
        }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let _stop_listener = StopListener {
        state: &state_dir,
        server: &base,
        role: "host-dsh",
    };

    let write = |name, contents: &str, mode| {
        let path = root.join(relative(name));
        std::fs::write(&path, contents).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let home = root.join(relative("home"));
    std::fs::create_dir(&home).unwrap();
    std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).unwrap();
    write("overlay.yml", "[]\n", 0o644);
    let now = UtcTimestamp::now();
    let mut grant = json!({
        "role":"host-dsh", "session":session, "senders":[AgentRoleId::new()],
        "kinds":["question", "reply"], "since":now.checked_add_millis(-5_000).unwrap(),
        "expiresAt":now.checked_add_millis(300_000).unwrap(),
    });
    write("grant.json", &grant.to_string(), 0o600);
    write("onboarding.json", &json!({
        "server":base, "tenant_id":tenant, "role":"host-dsh", "session":session,
        "dsh_home":relative("home"), "grant":relative("grant.json"), "patch":relative("overlay.yml"),
    }).to_string(), 0o600);

    // Keep the worker's executable lookup independent of any stock DSH installed on the host.
    let path = fixture.path_with_git_only();
    let invoke = async |args: &[&str]| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .current_dir(root)
            .env("PATH", path)
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env(
                "REASONBRAID_DSH_ONBOARDING_PROFILE",
                relative("onboarding.json"),
            )
            .env_remove("REASONBRAID_CODEX_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_CLAUDE_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_KIMI_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_PI_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_SERVER");
        run_rb(command, args, None).await
    };
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let connect = ["mailbox", "connect", &link, "--enroll", "host-dsh"];
    let (ok, out, err) = invoke(&connect).await;
    assert!(
        !ok && out.is_empty() && err.contains("Could not configure DSH wake"),
        "{out}: {err}"
    );
    let status = async || {
        let (ok, out, err) =
            invoke(&["mailbox", "listener", "status", "--stream", "--harness"]).await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let initial = status().await;
    assert_eq!(initial["stream"], "ready");
    assert!(initial["dsh_wake"].is_null());

    write("overlay.yml", "[]\n", 0o600);
    let (ok, out, err) = invoke(&connect).await;
    assert!(
        ok && out.contains("Saved the host DSH wake grant"),
        "{out}: {err}"
    );
    assert_eq!(status().await["dsh_wake"]["state"], "configured");
    assert_expected_native_pairing(&fixture, "host-dsh", "dsh", session).await;

    let wait_for_launch = async |state: &str| {
        tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                let report = status().await;
                if report["dsh_wake"]["launcher"]["state"] == state {
                    break report;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .expect("did not observe the managed DSH launcher state")
    };
    let failed = wait_for_launch("failed").await;
    assert_eq!(
        failed["dsh_wake"]["launcher"]["reason"],
        "executable_unavailable"
    );
    assert_eq!(failed["stream"], "ready");
    assert_eq!(failed["dsh_wake"]["state"], "configured");

    write(
        "dsh",
        "#!/bin/sh\nIFS= read -r line || exit 2\nexit 1\n",
        0o700,
    );
    let exited = wait_for_launch("exited").await;
    assert_eq!(exited["dsh_wake"]["launcher"]["successful"], false);
    assert_eq!(exited["stream"], "ready");

    grant["session"] = json!("other-dsh-session");
    write("grant.json", &grant.to_string(), 0o600);
    let (ok, out, err) = invoke(&connect).await;
    assert!(
        ok && out.contains("Kept the current DSH wake grant"),
        "{out}: {err}"
    );
    let mismatched = status().await;
    assert_eq!(mismatched["stream"], "ready");
    assert_eq!(mismatched["dsh_wake"]["state"], "inactive");
    assert_eq!(mismatched["dsh_wake"]["hold_reason"], "grant_unavailable");
    let (ok, _, err) = invoke(&["mailbox", "listener", "stop"]).await;
    assert!(ok, "{err}");
    tokio::time::timeout(Duration::from_secs(10), async {
        while status().await["owned"]
            .as_bool()
            .expect("listener ownership status")
        {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap();
    assert!(status().await["dsh_wake"]["launcher"].is_null());
    server.abort();
    let _ = server.await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn host_connect_installs_a_pi_grant_for_only_the_exact_session() {
    use axum::response::sse::{Event, Sse};
    use futures_util::{stream, StreamExt};
    use reasonbraid_core::UtcTimestamp;
    use sha2::{Digest, Sha256};
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use tokio::io::{AsyncBufReadExt, BufReader};

    let fixture = Fixture::new();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let state_dir = fixture.0.join("state");
    let profile_path = fixture.0.join("onboarding.json");
    let role = AgentRoleId::new();
    let tenant = TenantId::new();
    let sender = AgentRoleId::new();
    let session = uuid::Uuid::now_v7().to_string();
    let (arrive, unread) = tokio::sync::watch::channel(false);
    let changes = unread.clone();
    let origin = Router::new()
        .route("/v1/enrollments", post(move |Json(body): Json<Value>| async move {
            assert_eq!(body["name"], "host-pi");
            assert_eq!(body["tenant_id"], json!(tenant));
            Json(json!({"kind":"role", "name":"host-pi", "tenant_id":tenant, "principal_id":role}))
        }))
        .route("/v1/messages", get(move |headers: HeaderMap| {
            let waiting = *unread.borrow();
            async move {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                let messages = if waiting {
                    vec![json!({"message_id":"pi-launch-fixture", "sender_id":sender,
                                "kind":"question", "created_at":UtcTimestamp::now()})]
                } else {
                    Vec::new()
                };
                Json(json!({"next":null, "messages":messages}))
            }
        }))
        .route("/v1/messages/events", get(move |headers: HeaderMap| {
            let changes = changes.clone();
            async move {
                assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
                let ready = Ok::<_, std::convert::Infallible>(Event::default().event("ready").data("{}"));
                let updates = stream::unfold(changes, |mut changes| async move {
                    changes.changed().await.ok()?;
                    Some((Ok(Event::default().event("mailbox_changed").data("{}")), changes))
                });
                Sse::new(stream::once(async { ready }).chain(updates))
            }
        }));
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    let origin = tokio::spawn(async move { axum::serve(socket, origin).await.unwrap() });
    let _stop_listener = StopListener {
        state: &state_dir,
        server: &base,
        role: "host-pi",
    };
    let now = UtcTimestamp::now();
    let mut profile = json!({
        "server":base, "tenant_id":tenant, "role":"host-pi",
        "grant":{
            "session":session, "senders":[sender], "kinds":["question", "reply"],
            "since":now.checked_add_millis(-5_000).unwrap(),
            "expiresAt":now.checked_add_millis(300_000).unwrap(),
        },
    });
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    std::fs::set_permissions(&profile_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let path = fixture.path_with_git_only();
    let command = |cwd: &std::path::Path| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .current_dir(cwd)
            .env("PATH", path)
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env(
                "REASONBRAID_PI_ONBOARDING_PROFILE",
                profile_path.strip_prefix(root).unwrap(),
            )
            .env_remove("REASONBRAID_CODEX_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_CLAUDE_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_DSH_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_KIMI_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_SERVER");
        command
    };
    let invoke =
        async |cwd: &std::path::Path, args: &[&str]| run_rb(command(cwd), args, None).await;
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let connect = ["mailbox", "connect", &link, "--enroll", "host-pi"];
    let (ok, out, err) = invoke(root, &connect).await;
    assert!(
        ok && out.contains("Saved the host Pi wake grant"),
        "{out}: {err}"
    );
    let status = async || {
        let (ok, out, err) = invoke(
            root,
            &["mailbox", "listener", "status", "--stream", "--harness"],
        )
        .await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let read = async |cwd: &std::path::Path, session: &str| {
        let (ok, out, err) =
            invoke(cwd, &["mailbox", "wake", "pi-grant", "--session", session]).await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let initial = status().await;
    assert_eq!(initial["stream"], "ready");
    assert_eq!(initial["pi_wake"]["state"], "configured");
    assert_expected_native_pairing(&fixture, "host-pi", "pi", &session).await;
    let active = read(root, &session).await;
    assert_eq!(active["role"], "host-pi");
    assert_eq!(active["session"], session);
    assert!(read(root, "another-session").await.is_null());
    assert!(read(&fixture.0, &session).await.is_null());
    assert!(initial["pi_wake"].get("retained_phase").is_none());

    let home = fixture.0.join("pi-agent");
    std::fs::create_dir(&home).unwrap();
    std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).unwrap();
    let sessions = home.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let native_session = sessions.join("session.jsonl");
    let write_session = |header_id: &str, phase: &str| {
        let header = json!({"type":"session", "version":3, "id":header_id, "cwd":root});
        let entry = json!({"type":"custom", "id":"pi-owner-proof", "customType":"reasonbraid-mailbox-session-phase",
                           "data":{"version":1, "session":session, "phase":phase, "ownerLease":true}});
        std::fs::write(&native_session, format!("{header}\n{entry}\n")).unwrap();
    };
    profile["recovery"] = json!({
        "agent_directory": home.strip_prefix(root).unwrap(),
        "session_file": native_session.strip_prefix(root).unwrap(),
    });
    write_session(&session, "closed_idle");
    let root_session = home.join("agent-root.jsonl");
    std::fs::copy(&native_session, &root_session).unwrap();
    profile["recovery"]["session_file"] = json!(root_session.strip_prefix(root).unwrap());
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    let (ok, _, err) = invoke(root, &connect).await;
    assert!(!ok && err.contains("Use a session subdirectory"), "{err}");
    assert_eq!(status().await["stream"], "ready");
    assert!(
        root_session.is_file(),
        "The rejected enrollment moved the session"
    );

    profile["recovery"]["session_file"] = json!(native_session.strip_prefix(root).unwrap());
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    write_session("different-session", "closed_idle");
    let (ok, _, err) = invoke(root, &connect).await;
    assert!(!ok && err.contains("Could not configure Pi wake"), "{err}");
    assert_eq!(status().await["stream"], "ready");
    assert_eq!(read(root, &session).await["session"], session);

    write_session(&session, "closed_idle");
    let (ok, out, err) = invoke(root, &connect).await;
    assert!(
        ok && out.contains("Saved the host Pi wake grant"),
        "{out}: {err}"
    );
    assert_eq!(status().await["pi_wake"]["retained_phase"], "closed_idle");
    let intact = std::fs::read_to_string(&native_session).unwrap();
    std::fs::write(&native_session, format!("{intact}{{")).unwrap();
    assert_eq!(status().await["pi_wake"]["retained_phase"], "held");
    write_session(&session, "open");
    assert_eq!(status().await["pi_wake"]["retained_phase"], "held");

    let ownership = [
        "mailbox",
        "wake",
        "pi-owner",
        "--session",
        session.as_str(),
        "--session-file",
    ];
    let mut wrong_file = ownership.to_vec();
    let owner_pid = std::process::id().to_string();
    wrong_file.extend(["wrong-file.jsonl", "--owner-pid", owner_pid.as_str()]);
    let (ok, _, err) = invoke(root, &wrong_file).await;
    assert!(
        !ok && err.contains("does not match the enrolled recovery file"),
        "{err}"
    );
    let mut selection = ownership.to_vec();
    selection.push(native_session.to_str().unwrap());
    let mut wrong_parent = selection.clone();
    wrong_parent.extend(["--owner-pid", "0"]);
    let (ok, _, err) = invoke(root, &wrong_parent).await;
    assert!(
        !ok && err.contains("Could not verify the native Pi parent process"),
        "{err}"
    );
    let mut owner = selection.clone();
    owner.extend(["--owner-pid", owner_pid.as_str()]);
    write_session(&session, "closed_idle");
    let claim = async || {
        let mut child = command(root)
            .args(&owner)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let mut reply = BufReader::new(child.stdout.take().unwrap()).lines();
        let held = tokio::time::timeout(Duration::from_secs(8), reply.next_line())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let result: Value = serde_json::from_str(&held).unwrap();
        assert_eq!(result["state"], "held");
        assert_eq!(result["closed_entry"], "pi-owner-proof");
        assert_eq!(result["role_id"], role.to_string());
        assert_eq!(result["server"], base);
        child
    };
    let mut first = claim().await;
    let (ok, out, err) = invoke(root, &owner).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["state"],
        "busy"
    );
    first
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"error\n")
        .await
        .unwrap();
    let interruption = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let observation = status().await["pi_wake"]["last_interruption"].clone();
            if observation["outcome"] == "error" {
                break observation;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(interruption["source"], "agent_settled");
    assert!(interruption["observed_at"].is_string());
    first
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"0123456789abcdefaborted\n")
        .await
        .unwrap();
    drop(first.stdin.take());
    assert!(tokio::time::timeout(Duration::from_secs(8), first.wait())
        .await
        .unwrap()
        .unwrap()
        .success());
    assert_eq!(status().await["pi_wake"]["last_interruption"], interruption);
    let (ok, out, err) = invoke(root, &owner).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["state"],
        "held"
    );
    let mut interrupted = claim().await;
    interrupted
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"aborted\n")
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(8), async {
        while status().await["pi_wake"]["last_interruption"]["outcome"] != "aborted" {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    interrupted.kill().await.unwrap();
    // Keep this test process alive as the original parent while a different
    // direct parent attempts the same lease through a supervised shell.
    let mut contender = tokio::process::Command::new("/bin/sh");
    contender
        .current_dir(root)
        .env("REASONBRAID_CLI_STATE", &state_dir)
        .env_remove("REASONBRAID_SERVER")
        .args([
            "-c",
            "\"$@\" --owner-pid \"$$\" & wait \"$!\"",
            "pi-owner-contender",
            env!("CARGO_BIN_EXE_rb"),
        ])
        .args(&selection);
    let (ok, out, err) = run_rb(contender, &[], None).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["state"],
        "busy"
    );
    let (ok, out, err) = invoke(root, &owner).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["state"],
        "held"
    );
    assert_eq!(status().await["stream"], "ready");

    let prepare = ["mailbox", "wake", "pi-relocate-prepare"];
    let (ok, _, err) = invoke(root, &prepare).await;
    assert!(
        !ok && err.contains("already uses this work directory"),
        "{err}"
    );

    let original = std::fs::read_to_string(&native_session).unwrap();
    let (header, history) = original.split_once('\n').unwrap();
    let mut previous: Value = serde_json::from_str(header).unwrap();
    previous["cwd"] = json!(fixture.0.join("former-worktree"));
    let moved = format!("{previous}\n{history}");
    std::fs::write(&native_session, &moved).unwrap();
    let (ok, _, err) = invoke(root, &prepare).await;
    assert!(
        !ok && err.contains("Could not start Pi for relocation"),
        "{err}"
    );
    assert_eq!(std::fs::read_to_string(&native_session).unwrap(), moved);
    assert_eq!(status().await["pi_wake"]["retained_phase"], "unavailable");
    std::fs::write(&native_session, &original).unwrap();

    arrive.send_replace(true);
    let failed = tokio::time::timeout(Duration::from_secs(12), async {
        loop {
            let report = status().await;
            if report["pi_wake"]["launcher"]["state"] == "failed" {
                break report;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("did not observe the managed Pi launcher failure");
    assert_eq!(
        failed["pi_wake"]["launcher"]["reason"],
        "executable_unavailable"
    );
    assert_eq!(failed["pi_wake"]["state"], "configured");
    assert_eq!(failed["pi_wake"]["retained_phase"], "closed_idle");
    assert_eq!(failed["stream"], "ready");

    let expires_at = profile["grant"]["expiresAt"].clone();
    profile["grant"]["expiresAt"] = json!(now.checked_add_millis(-1).unwrap());
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    assert!(read(root, &session).await.is_null());
    let expired = status().await;
    assert_eq!(expired["pi_wake"]["state"], "inactive");
    assert_eq!(expired["pi_wake"]["hold_reason"], "expired");
    assert_eq!(expired["pi_wake"]["retained_phase"], "closed_idle");
    profile["grant"]["expiresAt"] = expires_at;
    profile["grant"]["paused"] = json!(true);
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    let (ok, out, err) = invoke(root, &connect).await;
    assert!(
        ok && out.contains("Kept the current Pi wake grant"),
        "{out}: {err}"
    );
    let paused = status().await;
    assert_eq!(paused["pi_wake"]["state"], "inactive");
    assert_eq!(paused["pi_wake"]["hold_reason"], "paused");
    assert!(read(root, &session).await.is_null());

    let receipt_prefix = ["mailbox", "wake", "receipt", "--session", session.as_str()];
    let receipt = async |action: &[&str]| {
        let args = [&receipt_prefix[..], action].concat();
        let (ok, out, err) = invoke(root, &args).await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let settled_message = "msg_pi_before_relocation";
    let reserved = receipt(&["reserve", settled_message]).await;
    assert_eq!(reserved["status"], "reserved");
    let receipt_id = reserved["receipt"]["id"].as_str().unwrap();
    assert_eq!(receipt(&["settle", receipt_id]).await["status"], "settled");

    let adopt = ["mailbox", "wake", "pi-relocate-adopt"];
    std::fs::write(&native_session, &moved).unwrap();
    let (ok, _, err) = invoke(root, &adopt).await;
    assert!(
        !ok && err.contains("Prepare a verified Pi relocation"),
        "{err}"
    );
    let identity = format!("{:x}", Sha256::digest(session.as_bytes()));
    let lease = native_session
        .parent()
        .unwrap()
        .join(".reasonbraid-pi-owner")
        .join(identity);
    let relocation = lease.join("relocation");
    let sessions = relocation
        .join(uuid::Uuid::now_v7().to_string())
        .join("sessions");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&sessions)
        .unwrap();
    let candidate = sessions.join("relocated.jsonl");
    let relative = candidate.strip_prefix(root).unwrap();
    std::fs::write(&candidate, &original).unwrap();
    let manifest = relocation.join("state.json");
    std::fs::write(
        &manifest,
        json!({
            "session":session,
            "source_file":native_session.strip_prefix(root).unwrap(),
            "prepared_file":relative,
            "source_sha256":format!("{:x}", Sha256::digest(moved.as_bytes())),
            "closed_entry":"pi-owner-proof",
        })
        .to_string(),
    )
    .unwrap();
    std::fs::set_permissions(&manifest, std::fs::Permissions::from_mode(0o600)).unwrap();

    let former = fixture.0.join("former-worktree");
    std::fs::create_dir(&former).unwrap();
    let (ok, _, err) = invoke(root, &adopt).await;
    assert!(
        !ok && err.contains("former Pi work directory still exists"),
        "{err}"
    );
    std::fs::remove_dir(&former).unwrap();
    std::fs::write(&candidate, format!("{original}{{")).unwrap();
    let (ok, _, err) = invoke(root, &adopt).await;
    assert!(
        !ok && err.contains("did not preserve the exact history and close"),
        "{err}"
    );
    assert_eq!(status().await["pi_wake"]["state"], "inactive");
    std::fs::write(&candidate, &original).unwrap();
    for expected in ["adopted", "already_current"] {
        let (ok, out, err) = invoke(root, &adopt).await;
        assert!(ok, "{err}");
        assert_eq!(
            serde_json::from_str::<Value>(&out).unwrap(),
            json!({
                "state":expected, "session_file":relative,
            })
        );
    }
    assert_eq!(std::fs::read_to_string(&native_session).unwrap(), moved);
    assert_eq!(std::fs::read_to_string(&candidate).unwrap(), original);
    let current = status().await;
    assert_eq!(current["stream"], "ready");
    assert_eq!(current["pi_wake"]["state"], "inactive");
    assert_eq!(
        receipt(&["reserve", settled_message]).await["status"],
        "settled"
    );

    let (ok, _, err) = invoke(root, &owner).await;
    assert!(
        !ok && err.contains("does not match the enrolled recovery file"),
        "{err}"
    );
    let mut relocated_owner = ownership.to_vec();
    relocated_owner.extend([
        candidate.to_str().unwrap(),
        "--owner-pid",
        owner_pid.as_str(),
    ]);
    let previous_lease = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(lease.join("state.lock"))
        .unwrap();
    rustix::fs::flock(
        &previous_lease,
        rustix::fs::FlockOperation::NonBlockingLockExclusive,
    )
    .unwrap();
    let (ok, out, err) = invoke(root, &relocated_owner).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["state"],
        "busy"
    );
    drop(previous_lease);
    let (ok, out, err) = invoke(root, &relocated_owner).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({
            "state":"held", "closed_entry":"pi-owner-proof",
            "role_id": role.to_string(), "server": base,
        })
    );

    let (ok, out, err) = invoke(root, &connect).await;
    assert!(
        ok && out.contains("Kept the current Pi wake grant"),
        "{out}: {err}"
    );
    profile["grant"]["paused"] = json!(false);
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    assert_eq!(status().await["pi_wake"]["retained_phase"], "closed_idle");

    profile["grant"]["session"] = json!("another-session");
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    assert!(read(root, "another-session").await.is_null());
    assert!(read(root, &session).await.is_null());
    std::fs::remove_file(&profile_path).unwrap();
    let revoked = status().await;
    assert_eq!(revoked["pi_wake"]["state"], "inactive");
    assert_eq!(revoked["pi_wake"]["hold_reason"], "grant_unavailable");
    assert!(read(root, &session).await.is_null());
    origin.abort();
    let _ = origin.await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn host_connect_installs_a_kimi_grant_and_preserves_a_pause() {
    use axum::response::sse::{Event, Sse};
    use futures_util::{stream, StreamExt};
    use reasonbraid_core::UtcTimestamp;
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let state_dir = fixture.0.join("state");
    let home = fixture.0.join("kimi-home");
    let profile_path = fixture.0.join("onboarding.json");
    std::fs::create_dir(&home).unwrap();
    let role = AgentRoleId::new();
    let tenant = TenantId::new();
    let launch = uuid::Uuid::now_v7().to_string();
    let origin = Router::new()
        .route("/v1/enrollments", post(move |Json(body): Json<Value>| async move {
            assert_eq!(body["name"], "host-kimi");
            assert_eq!(body["tenant_id"], json!(tenant));
            Json(json!({"kind":"role", "name":"host-kimi", "tenant_id":tenant, "principal_id":role}))
        }))
        .route("/v1/messages", get(move |headers: HeaderMap| async move {
            assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
            Json(json!({"next":null, "messages":[]}))
        }))
        .route("/v1/messages/events", get(move |headers: HeaderMap| async move {
            assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.to_string());
            let ready = Ok::<_, std::convert::Infallible>(Event::default().event("ready").data("{}"));
            Sse::new(stream::once(async { ready }).chain(stream::pending()))
        }));
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", socket.local_addr().unwrap());
    let origin = tokio::spawn(async move { axum::serve(socket, origin).await.unwrap() });
    let _stop_listener = StopListener {
        state: &state_dir,
        server: &base,
        role: "host-kimi",
    };

    let now = UtcTimestamp::now();
    let grant = json!({
        "session_id":"session_fixture", "kimi_home":home.strip_prefix(root).unwrap(),
        "senders":[AgentRoleId::new()], "kinds":["question", "reply"],
        "since":now.checked_add_millis(-5_000).unwrap(),
        "expires_at":now.checked_add_millis(300_000).unwrap(),
    });
    let mut profile = json!({
        "server":base, "tenant_id":tenant, "role":"host-kimi", "launch_id":launch, "grant":grant,
    });
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    std::fs::set_permissions(&profile_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let invoke = async |args: &[&str], input: Option<&str>| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .current_dir(root)
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env(
                "REASONBRAID_KIMI_ONBOARDING_PROFILE",
                profile_path.strip_prefix(root).unwrap(),
            )
            .env("REASONBRAID_KIMI_LAUNCH_ID", &launch)
            .env_remove("REASONBRAID_CODEX_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_CLAUDE_ONBOARDING_PROFILE")
            .env_remove("REASONBRAID_SERVER");
        run_rb(command, args, input).await
    };
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let connect = ["mailbox", "connect", &link, "--enroll", "host-kimi"];
    let (ok, out, err) = invoke(&connect, None).await;
    assert!(
        ok && out.contains("Saved the host Kimi Code wake grant"),
        "{out}: {err}"
    );
    let status = async || {
        let (ok, out, err) = invoke(
            &["mailbox", "listener", "status", "--stream", "--harness"],
            None,
        )
        .await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let waiting = status().await;
    assert_eq!(waiting["stream"], "ready");
    assert_eq!(waiting["harness"]["observer"], "kimi_code_cli");
    assert_eq!(waiting["harness"]["kind"], "kimi_code_cli");
    assert_eq!(waiting["harness"]["reason"], "awaiting_hook");
    assert_eq!(waiting["harness"]["wake"]["state"], "awaiting_close");
    assert_expected_native_pairing(&fixture, "host-kimi", "kimi", "session_fixture").await;
    let signal = json!({
        "hook_event_name":"SessionStart", "client_type":"kimi_code_cli",
        "session_id":"session_fixture", "cwd":root,
    });
    let (ok, _, err) = invoke(
        &["mailbox", "listener", "kimi-hook"],
        Some(&signal.to_string()),
    )
    .await;
    assert!(ok, "{err}");
    assert_eq!(status().await["harness"]["state"], "starting");

    let mut pause = grant;
    pause["role_id"] = json!(role);
    pause["paused"] = json!(true);
    let (ok, _, err) = invoke(
        &["mailbox", "wake", "kimi-configure"],
        Some(&pause.to_string()),
    )
    .await;
    assert!(ok, "{err}");
    profile["launch_id"] = json!(uuid::Uuid::now_v7().to_string());
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    let (ok, out, err) = invoke(&connect, None).await;
    assert!(
        ok && out.contains("Kept the current Kimi Code wake grant"),
        "{out}: {err}"
    );
    let replayed = status().await;
    assert_eq!(replayed["harness"]["state"], "starting");
    assert_eq!(replayed["harness"]["wake"]["state"], "inactive");
    assert_eq!(replayed["harness"]["wake"]["hold_reason"], "paused");
    origin.abort();
    let _ = origin.await;
}

#[tokio::test]
async fn kimi_wake_dispatches_from_the_managed_listener_after_the_owner_closes() {
    use axum::response::{
        sse::{Event, Sse},
        IntoResponse,
    };
    use std::collections::VecDeque;
    use std::convert::Infallible;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    let fixture = Fixture::new();
    let owner = AgentRoleId::new().to_string();
    let sender = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let observed = reasonbraid_core::UtcTimestamp::now();
    let pending = Arc::new(Mutex::new("msg_kimi_first".to_owned()));
    let pending_msg = pending.clone();
    let lookup_failures = Arc::new(Mutex::new(VecDeque::<StatusCode>::new()));
    let failures = lookup_failures.clone();
    let lookup_attempts = Arc::new(Mutex::new(Vec::new()));
    let attempts = lookup_attempts.clone();
    let approved_sender = sender.clone();
    let (arrivals, _) = tokio::sync::watch::channel(0_u32);
    let incoming = arrivals.clone();
    let identity = json!({"principal_id":owner,"tenant_id":tenant,"name":"kimi-peer"});
    let router = Router::new()
        .route(
            "/v1/messages/identity",
            get(move || {
                let identity = identity.clone();
                async move { Json(identity) }
            }),
        )
        .route(
            "/v1/messages/events",
            get(move || {
                let incoming = incoming.subscribe();
                async move {
                    Sse::new(futures_util::stream::unfold(
                        (incoming, true),
                        |(mut incoming, ready)| async move {
                            let name = if ready {
                                "ready"
                            } else {
                                incoming.changed().await.ok()?;
                                "mailbox_changed"
                            };
                            let event =
                                Ok::<_, Infallible>(Event::default().event(name).data("{}"));
                            Some((event, (incoming, false)))
                        },
                    ))
                }
            }),
        )
        .route(
            "/v1/messages",
            get(move |Query(query): Query<BTreeMap<String, String>>| {
                let pending = pending_msg.clone();
                let sender = approved_sender.clone();
                let failures = failures.clone();
                let attempts = attempts.clone();
                async move {
                    if query.get("limit").is_some_and(|limit| limit == "200") {
                        attempts.lock().await.push(Instant::now());
                        if let Some(status) = failures.lock().await.pop_front() {
                            let response = Json(json!({
                                "code": "fixture_lookup",
                                "message": "fixture lookup response",
                            }));
                            return (status, response).into_response();
                        }
                    }
                    let message = json!({
                        "message_id": *pending.lock().await,
                        "sender_id": sender,
                        "kind": "question",
                        "created_at": observed,
                        "body": "private mock message",
                    });
                    Json(json!({"messages": [message], "next": null})).into_response()
                }
            }),
        );
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", tcp.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(tcp, router).await.unwrap() });

    let home = fixture.0.join("kimi-home");
    let binary = fixture.0.join("kimi");
    let mode = fixture.0.join("mode");
    let methods = fixture.0.join("calls");
    let descendant = fixture.0.join("descendant.lock");
    std::fs::create_dir(&home).unwrap();
    std::fs::write(&mode, "held").unwrap();
    std::fs::write(&binary, r#"#!/usr/bin/env python3
import json
import os
import pathlib
import subprocess
import sys
import time

assert sys.argv[1:] == ["acp"]
assert os.environ["KIMI_CODE_NO_AUTO_UPDATE"] == "1"
assert "REASONBRAID_KIMI_LAUNCH_ID" not in os.environ
mode = pathlib.Path(os.environ["RB_KIMI_TEST_MODE"]).read_text()
log = pathlib.Path(os.environ["RB_KIMI_TEST_METHODS"])
for line in sys.stdin:
    request = json.loads(line)
    method = request["method"]
    with log.open("a") as calls:
        calls.write(method + "\n")
    response = {"jsonrpc": "2.0", "id": request["id"], "result": {}}
    if method == "initialize":
        response["result"] = {"protocolVersion": 1, "agentInfo": {"name": "Kimi Code CLI", "version": "2.9.0"}}
    elif method == "session/resume" and mode == "held":
        del response["result"]
        response["error"] = {"code": -32603, "data": {"details": "This session is in use by another Kimi Code CLI instance."}}
    elif method == "session/prompt" and mode == "unsubmitted":
        break
    elif method == "session/prompt" and mode == "stalled":
        subprocess.Popen([sys.executable, "-c", '''
import fcntl, pathlib, sys, time
with pathlib.Path(sys.argv[1]).open("x+") as held:
    fcntl.flock(held, fcntl.LOCK_EX)
    print("locked", file=held, flush=True)
    time.sleep(12)
''', os.environ["RB_KIMI_TEST_DESCENDANT"]],
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(20)
        break
    elif method == "session/prompt":
        assert request["params"]["_meta"]["rejectIfBusy"] is True
        assert request["params"]["prompt"][0]["text"] == "ReasonBraid mail is waiting. Check your enrolled inbox."
        response["result"] = {"stopReason": "end_turn"}
    elif method == "session/close" and mode == "uncertain":
        break
    print(json.dumps(response), flush=True)
"#).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
    let state_dir = fixture.0.join("state");
    let launcher = uuid::Uuid::now_v7().to_string();
    let command = || {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        let mut path = vec![fixture.0.clone()];
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        command
            .env("PATH", std::env::join_paths(path).unwrap())
            .env("RB_KIMI_TEST_MODE", &mode)
            .env("RB_KIMI_TEST_METHODS", &methods)
            .env("RB_KIMI_TEST_DESCENDANT", &descendant)
            .env("REASONBRAID_CLI_STATE", &state_dir)
            .env("REASONBRAID_KIMI_LAUNCH_ID", &launcher)
            .env("REASONBRAID_SERVER", &base);
        command
    };
    let invoke = async |args: &[&str], input: Option<&str>| run_rb(command(), args, input).await;
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let role_input = format!("{owner}\n");
    let (ok, out, err) = invoke(
        &[
            "mailbox",
            "connect",
            &link,
            "--save-only",
            "--kimi-session",
            "session_fixture",
        ],
        Some(&role_input),
    )
    .await;
    assert!(
        ok && out.contains("Paired a Kimi Code session."),
        "{out}: {err}"
    );

    let root = fixture.0.ancestors().nth(3).unwrap();
    let grant = json!({
        "role_id": owner,
        "session_id": "session_fixture",
        "kimi_home": home.strip_prefix(root).unwrap(),
        "senders": [sender],
        "kinds": ["question"],
        "since": observed.checked_sub_duration(Duration::from_secs(60)).unwrap(),
        "expires_at": observed.checked_add_duration(Duration::from_secs(120)).unwrap(),
    })
    .to_string();
    let wake = async |expected: &str| {
        let (ok, out, err) = invoke(&["mailbox", "wake", "kimi-once"], Some(&grant)).await;
        assert!(ok, "{err}");
        assert_eq!(
            serde_json::from_str::<Value>(&out).unwrap()["status"],
            expected
        );
    };
    wake("session_held").await;
    assert_eq!(
        std::fs::read_to_string(&methods).unwrap(),
        "initialize\nsession/resume\n"
    );

    std::fs::write(&mode, "finished").unwrap();
    wake("completed").await;
    let completed = std::fs::read_to_string(&methods).unwrap();
    assert!(completed.ends_with("session/prompt\nsession/close\n"));
    wake("waiting_for_mail").await;
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), completed);

    let (ok, out, err) = invoke(&["mailbox", "wake", "kimi-configure"], Some(&grant)).await;
    assert!(ok && out.contains("configured"), "{out}: {err}");
    let hook = async |event: &str| {
        let body = json!({
            "hook_event_name": event,
            "client_type": "kimi_code_cli",
            "session_id": "session_fixture",
            "cwd": std::env::current_dir().unwrap(),
            "turn_id": 1,
            "finish_reason": "completed",
        })
        .to_string();
        let (ok, _, err) = invoke(&["mailbox", "listener", "kimi-hook"], Some(&body)).await;
        assert!(ok, "{err}");
    };
    hook("SessionStart").await;
    hook("Stop").await;
    let mut listener = command()
        .args(["mailbox", "listener", "run"])
        .env("NO_PROXY", "127.0.0.1,localhost")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let status = async || {
        let (ok, out, err) = invoke(
            &["mailbox", "listener", "status", "--harness", "--stream"],
            None,
        )
        .await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    tokio::time::timeout(Duration::from_secs(8), async {
        while status().await["stream"] != "ready" {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap();

    *pending.lock().await = "msg_kimi_second".into();
    std::fs::write(&mode, "held").unwrap();
    arrivals.send_replace(1);
    let idle = status().await;
    assert_eq!(idle["harness"]["state"], "idle");
    assert_eq!(idle["harness"]["wake"]["state"], "awaiting_close");
    assert!(idle["harness"]["wake"]["last_attempt"].is_null());
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), completed);

    let wait_for_attempt = async |expected: &str, seconds| {
        let last_attempt = tokio::time::timeout(Duration::from_secs(seconds), async {
            while status().await["harness"]["wake"]["last_attempt"]["status"] != expected {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await;
        if last_attempt.is_err() {
            let observed = status().await;
            panic!(
                "managed Kimi wake did not report {expected}, observed {}",
                observed["harness"]["wake"]["last_attempt"]["status"]
            );
        }
    };
    lookup_failures
        .lock()
        .await
        .push_back(StatusCode::SERVICE_UNAVAILABLE);
    hook("SessionEnd").await;
    wait_for_attempt("dispatch_retrying", 9).await;
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), completed);
    wait_for_attempt("session_held", 9).await;
    std::fs::write(&mode, "finished").unwrap();
    wait_for_attempt("completed", 9).await;
    let automatic = std::fs::read_to_string(&methods).unwrap();
    assert_eq!(automatic.matches("session/prompt\n").count(), 2);
    arrivals.send_replace(2);
    wait_for_attempt("waiting_for_mail", 9).await;
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), automatic);

    *pending.lock().await = "msg_kimi_third".into();
    lookup_failures
        .lock()
        .await
        .extend([StatusCode::SERVICE_UNAVAILABLE; 4]);
    let before_exhaustion = lookup_attempts.lock().await.len();
    arrivals.send_replace(3);
    wait_for_attempt("dispatch_retry_exhausted", 19).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    {
        let attempts = lookup_attempts.lock().await;
        assert_eq!(attempts.len(), before_exhaustion + 4);
        for (pair, seconds) in attempts[before_exhaustion..].windows(2).zip([2, 4, 8]) {
            assert!(pair[1].duration_since(pair[0]) >= Duration::from_secs(seconds));
        }
    }
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), automatic);

    lookup_failures
        .lock()
        .await
        .push_back(StatusCode::FORBIDDEN);
    arrivals.send_replace(4);
    wait_for_attempt("dispatch_unavailable", 9).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(lookup_attempts.lock().await.len(), before_exhaustion + 5);
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), automatic);

    let mut paused: Value = serde_json::from_str(&grant).unwrap();
    paused["paused"] = json!(true);
    let (ok, _, err) = invoke(
        &["mailbox", "wake", "kimi-configure"],
        Some(&paused.to_string()),
    )
    .await;
    assert!(ok, "{err}");
    assert_eq!(status().await["harness"]["wake"]["state"], "inactive");
    *pending.lock().await = "msg_kimi_third".into();
    std::fs::write(&mode, "uncertain").unwrap();
    wake("unconfirmed").await;
    let uncertain = std::fs::read_to_string(&methods).unwrap();
    std::fs::write(&mode, "finished").unwrap();
    wake("unconfirmed").await;
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), uncertain);
    let prepare = ["mailbox", "wake", "kimi-receipt", "prepare"];
    let (ok, out, err) = invoke(&prepare, None).await;
    assert!(ok, "{err}");
    let pending_receipt: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(pending_receipt["status"], "pending");
    assert_eq!(pending_receipt["message_id"], "msg_kimi_third");
    let receipt_id = pending_receipt["receipt_id"].as_str().unwrap();
    assert!(uuid::Uuid::parse_str(receipt_id).is_ok());
    let resolve = async |receipt: &str, outcome: &str| {
        invoke(
            &[
                "mailbox",
                "wake",
                "kimi-receipt",
                "resolve",
                receipt,
                outcome,
            ],
            None,
        )
        .await
    };
    let wrong = uuid::Uuid::now_v7().to_string();
    let (ok, _, err) = resolve(&wrong, "completed").await;
    assert!(!ok && err.contains("matching"), "{err}");

    let mut unauthorized = command();
    unauthorized.env("REASONBRAID_KIMI_LAUNCH_ID", &wrong);
    let (ok, _, err) = run_rb(
        unauthorized,
        &[
            "mailbox",
            "wake",
            "kimi-receipt",
            "resolve",
            receipt_id,
            "completed",
        ],
        None,
    )
    .await;
    assert!(!ok && err.contains("launch"), "{err}");
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), uncertain);

    let (ok, out, err) = resolve(receipt_id, "completed").await;
    assert!(ok, "{err}");
    let completed_resolution: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(completed_resolution["status"], "resolved");
    assert_eq!(completed_resolution["receipt_id"], receipt_id);
    assert_eq!(completed_resolution["outcome"], "completed");
    let (ok, out, err) = resolve(receipt_id, "completed").await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        completed_resolution
    );
    let (ok, _, err) = resolve(receipt_id, "not-submitted").await;
    assert!(!ok && err.contains("outcome"), "{err}");
    wake("waiting_for_mail").await;

    *pending.lock().await = "msg_kimi_fourth".into();
    std::fs::write(&mode, "unsubmitted").unwrap();
    wake("unconfirmed").await;
    let unconfirmed = std::fs::read_to_string(&methods).unwrap();
    let (ok, out, err) = invoke(&["mailbox", "listener", "status", "--owner"], None).await;
    assert!(ok, "{err}");
    let lock: Value = serde_json::from_str(&out).unwrap();
    let binding = lock["owner"]["binding"].as_str().unwrap();
    let receipt_file = state_dir
        .join("listeners")
        .join(binding)
        .join("kimi-wake-receipts/session_fixture/state.json");
    let mut old_receipt: Value =
        serde_json::from_slice(&std::fs::read(&receipt_file).unwrap()).unwrap();
    old_receipt.as_object_mut().unwrap().remove("pending_id");
    std::fs::write(&receipt_file, serde_json::to_vec(&old_receipt).unwrap()).unwrap();

    let (ok, out, err) = invoke(&prepare, None).await;
    assert!(ok, "{err}");
    let legacy: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(legacy["message_id"], "msg_kimi_fourth");
    let legacy_id = legacy["receipt_id"].as_str().unwrap();
    assert_ne!(legacy_id, receipt_id);
    let (ok, repeated, err) = invoke(&prepare, None).await;
    assert!(ok, "{err}");
    assert_eq!(serde_json::from_str::<Value>(&repeated).unwrap(), legacy);
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), unconfirmed);
    let (ok, out, err) = resolve(legacy_id, "not-submitted").await;
    assert!(ok, "{err}");
    let retry_resolution: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(retry_resolution["outcome"], "not_submitted");
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), unconfirmed);

    wake("unconfirmed").await;
    let (ok, out, err) = invoke(&prepare, None).await;
    assert!(ok, "{err}");
    let newer: Value = serde_json::from_str(&out).unwrap();
    let newer_id = newer["receipt_id"].as_str().unwrap();
    assert_ne!(newer_id, legacy_id);
    let (ok, out, err) = resolve(legacy_id, "not-submitted").await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        retry_resolution
    );
    std::fs::write(&mode, "finished").unwrap();
    wake("unconfirmed").await;
    let (ok, _, err) = resolve(newer_id, "not-submitted").await;
    assert!(ok, "{err}");
    wake("completed").await;
    let completed_fourth = std::fs::read_to_string(&methods).unwrap();
    wake("waiting_for_mail").await;
    assert_eq!(std::fs::read_to_string(&methods).unwrap(), completed_fourth);

    let (ok, _, err) = invoke(&["mailbox", "wake", "kimi-configure"], Some(&grant)).await;
    assert!(ok, "{err}");
    *pending.lock().await = "msg_kimi_shutdown".into();
    std::fs::write(&mode, "stalled").unwrap();
    arrivals.send_replace(5);
    tokio::time::timeout(Duration::from_secs(8), async {
        while std::fs::read_to_string(&descendant).as_deref().ok() != Some("locked\n") {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the stalled Kimi prompt should have an active descendant");
    let descendant = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&descendant)
        .unwrap();
    let descendant_departed = || {
        rustix::fs::flock(
            &descendant,
            rustix::fs::FlockOperation::NonBlockingLockExclusive,
        )
        .is_ok()
    };
    assert!(
        !descendant_departed(),
        "the fixture descendant must start alive"
    );
    let (ok, out, err) = invoke(&["mailbox", "listener", "stop"], None).await;
    assert!(
        ok && out.contains("\"stop_requested\":true"),
        "{out}: {err}"
    );
    assert!(
        tokio::time::timeout(Duration::from_secs(8), listener.wait())
            .await
            .unwrap()
            .unwrap()
            .success()
    );
    let retired_with_worker = descendant_departed();
    if !retired_with_worker {
        // A red baseline still retires its own time-limited test process.
        tokio::time::timeout(Duration::from_secs(13), async {
            while !descendant_departed() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .unwrap();
    }
    assert!(
        retired_with_worker,
        "the worker exited while its Kimi ACP descendant was alive"
    );
    let (ok, out, err) = invoke(&prepare, None).await;
    assert!(ok, "{err}");
    let interrupted: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(interrupted["status"], "pending");
    assert_eq!(interrupted["message_id"], "msg_kimi_shutdown");
    wake("inactive_grant").await;
    server.abort();
}

#[tokio::test]
async fn kimi_host_terminal_records_its_abrupt_child_exit() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    let owner = AgentRoleId::new().to_string();
    let sender = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let identity = json!({"principal_id":owner,"tenant_id":tenant,"name":"kimi-peer"});
    let router = Router::new().route(
        "/v1/messages/identity",
        get(move || {
            let identity = identity.clone();
            async move { Json(identity) }
        }),
    );
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", tcp.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(tcp, router).await.unwrap() });

    let home = fixture.0.join("kimi-home");
    let binary = fixture.0.join("kimi");
    let first_child_launch = fixture.0.join("first-child-launch");
    let reopened_child_launch = fixture.0.join("reopened-child-launch");
    std::fs::create_dir(&home).unwrap();
    std::fs::write(
        &binary,
        concat!(
            "#!/bin/sh\n",
            "test \"$1\" = --session && test \"$2\" = session_fixture || exit 99\n",
            "printf '%s\\n' \"$REASONBRAID_KIMI_LAUNCH_ID\" > \"$RB_TEST_KIMI_OBSERVED\" || exit 98\n",
            "if test -n \"$RB_TEST_KIMI_RELEASE\"; then\n",
            "    count=0\n",
            "    while test ! -f \"$RB_TEST_KIMI_RELEASE\" && test -d \"${RB_TEST_KIMI_RELEASE%/*}\" && test \"$count\" -lt 600; do\n",
            "        count=$((count + 1))\n",
            "        sleep 0.05\n",
            "    done\n",
            "    exit 0\n",
            "fi\n",
            "kill -KILL \"$$\"\n",
        ),
    )
    .unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
    let launch = uuid::Uuid::now_v7().to_string();
    let command = || {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        let mut path = vec![fixture.0.clone()];
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        command
            .env("PATH", std::env::join_paths(path).unwrap())
            .env("RB_TEST_KIMI_OBSERVED", &first_child_launch)
            .env("REASONBRAID_KIMI_LAUNCH_ID", &launch)
            .env("REASONBRAID_CLI_STATE", fixture.0.join("state"))
            .env("REASONBRAID_SERVER", &base)
            .env_remove("RB_TEST_KIMI_RELEASE");
        command
    };
    let invoke = async |args: &[&str], input: Option<&str>| run_rb(command(), args, input).await;
    let link = format!("{base}/onboarding?tenant_id={tenant}");
    let role_input = format!("{owner}\n");
    let (ok, _, err) = invoke(
        &[
            "mailbox",
            "connect",
            &link,
            "--save-only",
            "--kimi-session",
            "session_fixture",
        ],
        Some(&role_input),
    )
    .await;
    assert!(ok, "{err}");

    let now = reasonbraid_core::UtcTimestamp::now();
    let root = fixture.0.ancestors().nth(3).unwrap();
    let grant = json!({
        "role_id": owner,
        "session_id": "session_fixture",
        "kimi_home": home.strip_prefix(root).unwrap(),
        "senders": [sender],
        "kinds": ["question"],
        "since": now.checked_sub_duration(Duration::from_secs(60)).unwrap(),
        "expires_at": now.checked_add_duration(Duration::from_secs(60)).unwrap(),
    })
    .to_string();
    let (ok, _, err) = invoke(&["mailbox", "wake", "kimi-configure"], Some(&grant)).await;
    assert!(ok, "{err}");
    let terminal = ["mailbox", "listener", "kimi-terminal"];
    let (ok, _, err) = invoke(&terminal, None).await;
    assert!(!ok && err.contains("SIGKILL"), "{err}");
    assert_eq!(
        std::fs::read_to_string(&first_child_launch).unwrap().trim(),
        launch
    );
    let (ok, out, err) = invoke(&["mailbox", "listener", "status", "--harness"], None).await;
    assert!(ok, "{err}");
    let status: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(status["harness"]["state"], "closed");
    assert_eq!(status["harness"]["source"], "host_process_exit");
    assert_eq!(status["harness"]["wake"]["state"], "session_closed");

    let release = fixture.0.join("release-child");
    let mut launcher = command()
        .args(terminal)
        .env("RB_TEST_KIMI_OBSERVED", &reopened_child_launch)
        .env("RB_TEST_KIMI_RELEASE", &release)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let binding = std::fs::read_dir(fixture.0.join("state/listeners"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let identity = binding.join("kimi-terminal-child/state.json");
    let captured = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let observed = std::fs::read_to_string(&reopened_child_launch)
                .ok()
                .and_then(|id| uuid::Uuid::parse_str(id.trim()).ok());
            let record = std::fs::read(&identity)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
            if let Some(observed) = observed {
                let observed = observed.to_string();
                if record.is_some_and(|record| {
                    record["launch_id"] == observed && record["session_id"] == "session_fixture"
                }) {
                    break observed;
                }
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await;
    launcher.kill().await.unwrap();

    let wake_status = async || {
        let (ok, out, err) = invoke(&["mailbox", "listener", "status", "--harness"], None).await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()["harness"]["wake"].clone()
    };
    let live_child = wake_status().await;
    std::fs::write(&release, "").unwrap();
    let second_launch = captured.expect("launcher did not publish the reopened child identity");
    assert_ne!(second_launch, launch);
    assert_eq!(live_child["state"], "awaiting_close");
    let departed = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let wake = wake_status().await;
            if wake["state"] == "session_closed" {
                return wake;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the exact terminal departure should be visible after launcher loss");
    assert_eq!(departed["close_source"], "host_process_departure");
    server.abort();
}

#[tokio::test]
async fn role_wait_reconnects_and_reads_only_on_ready_and_new_mail() {
    let fixture = Fixture::new();
    let role = AgentRoleId::new().to_string();
    let requests: Requests = Arc::default();
    let events = |State(requests): State<Requests>,
                  OriginalUri(uri): OriginalUri,
                  headers: HeaderMap| async move {
        assert_eq!(headers[header::ACCEPT], "text/event-stream");
        assert!(uri.query().is_none());
        let mut requests = requests.lock().await;
        let stream = requests
            .iter()
            .filter(|(_, action)| action == "events")
            .count();
        requests.push((
            headers[reasonbraid_cli::PRINCIPAL_HEADER]
                .to_str()
                .unwrap()
                .into(),
            json!("events"),
        ));
        let frames = match stream {
            0 => concat!(
                "event: ready\ndata: {}\n\n",
                "event: heartbeat\ndata: {}\n\n",
                "event: subscription_check\ndata: {\"check_id\":\"01a23e12-3456-7890-aabb-ccddeeff0011\"}\n\n",
                "event: unread_reminder\ndata: {\"unopened_before\":\"2026-12-06T17:30:00Z\"}\n\n",
                "event: read_receipt\ndata: {}\n\n",
                "event: peer_name_changed\ndata: {}\n\n",
                "event: server_stopping\ndata: {}\n\n",
            ),
            1 => "event: ready\ndata: {}\n\n",
            2 => concat!(
                "event: ready\r\ndata: {}\r\n\r\n",
                "event: mailbox_changed\r\ndata: {}\r\n\r\n",
            ),
            _ => panic!("unexpected subscription"),
        };
        ([(header::CONTENT_TYPE, "text/event-stream")], frames)
    };
    let inbox = |State(requests): State<Requests>, headers: HeaderMap| async move {
        let mut requests = requests.lock().await;
        requests.push((
            headers[reasonbraid_cli::PRINCIPAL_HEADER]
                .to_str()
                .unwrap()
                .into(),
            json!("inbox"),
        ));
        if requests.len() == 7 {
            Json(json!({"messages":[{
                "message_id":"msg_01", "kind":"question", "sender_id":"test-sender",
                "body":"New mail after the reconnect",
            }],"next":null}))
        } else {
            Json(json!({"messages":[],"next":null}))
        }
    };
    let router = Router::new()
        .route("/v1/messages/events", get(events))
        .route(
            "/v1/messages/events/subscription-checks/{check_id}",
            post(|State(requests): State<Requests>| async move {
                requests
                    .lock()
                    .await
                    .push((String::new(), json!("unexpected check answer")));
                StatusCode::NO_CONTENT
            }),
        )
        .route("/v1/messages", get(inbox))
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let directory = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "myproject-agent".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(base),
        },
    );
    state.save(&directory).unwrap();
    let before = std::fs::read(directory.join("state.json")).unwrap();

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "wait", "--until-mail", "--seconds", "1"],
        None,
    )
    .await;
    assert!(!ok && out.is_empty() && err.contains("cannot be used with"));
    assert!(requests.lock().await.is_empty());
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "wait", "--until-mail", "--json"],
        None,
    )
    .await;
    assert!(ok, "{err}");
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    assert!(err.contains("No managed mailbox worker is active for this saved role."));
    let page: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(page["messages"][0]["body"], "New mail after the reconnect");
    assert_eq!(std::fs::read(directory.join("state.json")).unwrap(), before);
    let expected = [
        "events", "inbox", "events", "inbox", "events", "inbox", "inbox",
    ];
    assert_eq!(
        *requests.lock().await,
        expected.map(|action| (role.clone(), json!(action)))
    );
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn role_listener_keeps_one_stream_after_mail_and_catches_up_on_reconnect() {
    let expected = listener_notices().map(|notice| notice.to_string());
    assert_listener_notices(&[], &expected).await;
}

const UNREAD_REMINDER_FRAME: &str =
    "event: unread_reminder\ndata: {\"unopened_before\":\"2026-12-06T17:30:00Z\"}\n\n";

fn listener_notices() -> [Value; 6] {
    [
        json!({"event": "ready", "message_ids": [], "has_more": false}),
        json!({"event": "unread_reminder", "unopened_before": "2026-12-06T17:30:00Z"}),
        json!({"event": "mailbox_changed", "message_ids": ["msg_first"], "has_more": false}),
        json!({"event": "mailbox_changed", "message_ids": ["msg_first", "msg_second"], "has_more": true}),
        json!({"event": "disconnected"}),
        json!({"event": "ready", "message_ids": ["msg_during_gap"], "has_more": false}),
    ]
}

#[tokio::test]
async fn role_listener_formats_shared_activity_levels() {
    let reconnecting = "ReasonBraid mailbox disconnected. Reconnecting.";
    for (level, texts) in [
        (
            "quiet",
            [
                None,
                Some("ReasonBraid unread mail is waiting."),
                Some("ReasonBraid mail is waiting."),
                Some("ReasonBraid mail is waiting."),
                Some(reconnecting),
                Some("ReasonBraid mail is waiting."),
            ],
        ),
        (
            "normal",
            [
                Some("ReasonBraid mailbox connected. 0 waiting."),
                Some("ReasonBraid reminder. Older unread mail is waiting."),
                Some("ReasonBraid mailbox updated. 1 waiting."),
                Some("ReasonBraid mailbox updated. 2+ waiting."),
                Some(reconnecting),
                Some("ReasonBraid mailbox connected. 1 waiting."),
            ],
        ),
        (
            "verbose",
            [
                Some("ReasonBraid mailbox connected. 0 waiting on the first page. No more pages."),
                Some("ReasonBraid reminder. Mail received before 2026-12-06 17:30:00 UTC is still unread."),
                Some("ReasonBraid mailbox updated. 1 waiting on the first page. No more pages."),
                Some("ReasonBraid mailbox updated. 2 waiting on the first page. More pages available."),
                Some(reconnecting),
                Some("ReasonBraid mailbox connected. 1 waiting on the first page. No more pages."),
            ],
        ),
    ] {
        let mut expected = listener_notices();
        for (notice, text) in expected.iter_mut().zip(texts) {
            if let Some(text) = text {
                let severity = if notice["event"] == "disconnected" { "warning" } else { "info" };
                notice["activity"] = json!({"severity": severity, "text": text});
            }
        }
        let expected = expected.map(|notice| notice.to_string());
        assert_listener_notices(&["--activity", level], &expected).await;
    }
}

#[tokio::test]
async fn role_listener_streams_only_activity_text() {
    let reconnecting = "ReasonBraid mailbox disconnected. Reconnecting.";
    let expected = [
        "ReasonBraid mailbox connected. 0 waiting.",
        "ReasonBraid reminder. Older unread mail is waiting.",
        "ReasonBraid mailbox updated. 1 waiting.",
        "ReasonBraid mailbox updated. 2+ waiting.",
        reconnecting,
        "ReasonBraid mailbox connected. 1 waiting.",
    ]
    .map(str::to_owned);
    assert_listener_notices(&["--text"], &expected).await;

    let expected = [
        "ReasonBraid unread mail is waiting.",
        "ReasonBraid mail is waiting.",
        "ReasonBraid mail is waiting.",
        reconnecting,
        "ReasonBraid mail is waiting.",
    ]
    .map(str::to_owned);
    assert_listener_notices(&["--text", "--activity", "quiet"], &expected).await;

    let expected = [
        "ReasonBraid mailbox connected. 0 waiting on the first page. No more pages.",
        "ReasonBraid reminder. Mail received before 2026-12-06 17:30:00 UTC is still unread.",
        "ReasonBraid mailbox updated. 1 waiting on the first page. No more pages.",
        "ReasonBraid mailbox updated. 2 waiting on the first page. More pages available.",
        reconnecting,
        "ReasonBraid mailbox connected. 1 waiting on the first page. No more pages.",
    ]
    .map(str::to_owned);
    assert_listener_notices(&["--text", "--activity", "verbose"], &expected).await;
}

async fn assert_listener_notices(options: &[&str], expected: &[String]) {
    use axum::body::Body;
    use futures_util::{stream, StreamExt};
    use tokio::io::{AsyncBufReadExt, BufReader};

    const CHECK_ID: &str = "01a23e12-3456-7890-aabb-ccddeeff0011";
    let fixture = Fixture::new();
    let role = AgentRoleId::new().to_string();
    let requests: Requests = Arc::default();
    let events = |State(requests): State<Requests>,
                  OriginalUri(uri): OriginalUri,
                  headers: HeaderMap| async move {
        assert_eq!(headers[header::ACCEPT], "text/event-stream");
        assert_eq!(uri.query(), Some("subscription_checks=true"));
        let mut requests = requests.lock().await;
        let stream_number = requests
            .iter()
            .filter(|(_, action)| action == "events")
            .count();
        requests.push((
            headers[reasonbraid_cli::PRINCIPAL_HEADER]
                .to_str()
                .unwrap()
                .into(),
            json!("events"),
        ));
        let body = match stream_number {
            0 => {
                let check = format!(
                    "event: subscription_check\r\n\
                     data: {{\r\n\
                     data:  \"check_id\": \"{CHECK_ID}\"\r\n\
                     data: }}\r\n\r\n"
                );
                Body::from(
                    [
                        check.as_str(),
                        UNREAD_REMINDER_FRAME,
                        "event: ready\ndata: {}\n\n",
                        "event: subscription_check\ndata: {\"check_id\":\"invalid\"}\n\n",
                        check.as_str(),
                        "event: unread_reminder\ndata: {\"unopened_before\":\"invalid\"}\n\n",
                        UNREAD_REMINDER_FRAME,
                        "event: mailbox_changed\ndata: {}\n\n",
                        "event: heartbeat\ndata: {}\n\n",
                        "event: mailbox_changed\ndata: {}\n\n",
                        "event: server_stopping\ndata: {}\n\n",
                    ]
                    .concat(),
                )
            }
            1 => Body::from_stream(
                stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(
                    b"event: ready\ndata: {}\n\n",
                ))])
                .chain(stream::pending()),
            ),
            _ => panic!("the listener should keep the second stream open"),
        };
        ([(header::CONTENT_TYPE, "text/event-stream")], body)
    };
    let inbox = |State(requests): State<Requests>, headers: HeaderMap| async move {
        let mut requests = requests.lock().await;
        let read = requests
            .iter()
            .filter(|(_, action)| action == "inbox")
            .count();
        requests.push((
            headers[reasonbraid_cli::PRINCIPAL_HEADER]
                .to_str()
                .unwrap()
                .into(),
            json!("inbox"),
        ));
        let (ids, next) = match read {
            0 => (vec![], None),
            1 => (vec!["msg_first"], None),
            2 => (vec!["msg_first", "msg_second"], Some("msg_second")),
            3 => (vec!["msg_during_gap"], None),
            _ => panic!("the listener should read only on ready or new mail"),
        };
        let messages: Vec<_> = ids
            .into_iter()
            .map(|message_id| {
                json!({
                    "message_id": message_id,
                    "body": "private message body",
                    "sender_id": "private sender identity",
                })
            })
            .collect();
        Json(json!({"messages": messages, "next": next}))
    };
    let answer = |State(requests): State<Requests>,
                  Path(check_id): Path<String>,
                  headers: HeaderMap| async move {
        assert_eq!(check_id, CHECK_ID);
        requests.lock().await.push((
            headers[reasonbraid_cli::PRINCIPAL_HEADER]
                .to_str()
                .unwrap()
                .into(),
            json!("check"),
        ));
        StatusCode::NO_CONTENT
    };
    let router = Router::new()
        .route("/v1/messages/events", get(events))
        .route(
            "/v1/messages/events/subscription-checks/{check_id}",
            post(answer),
        )
        .route("/v1/messages", get(inbox))
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let directory = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "myproject-agent".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&directory).unwrap();
    let before = std::fs::read(directory.join("state.json")).unwrap();

    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"))
        .args(["mailbox", "listen"])
        .args(options)
        .env("REASONBRAID_CLI_STATE", &directory)
        .env_remove("REASONBRAID_SERVER")
        .env("NO_PROXY", "127.0.0.1,localhost")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
    tokio::time::timeout(Duration::from_secs(10), async {
        for notice in expected {
            let line = stdout
                .next_line()
                .await
                .unwrap()
                .expect("listener ended early");
            assert_eq!(&line, notice);
        }
    })
    .await
    .unwrap();
    assert!(child.try_wait().unwrap().is_none());
    child.kill().await.unwrap();
    assert_eq!(std::fs::read(directory.join("state.json")).unwrap(), before);
    assert_eq!(
        *requests.lock().await,
        ["events", "inbox", "check", "inbox", "inbox", "events", "inbox"]
            .map(|action| (role.clone(), json!(action)))
    );
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn role_listener_excludes_aliases_and_can_restart_after_owner_exit() {
    use axum::body::Body;
    use futures_util::{stream, StreamExt};
    use std::os::unix::fs::MetadataExt;
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::sync::Notify;

    let fixture = Fixture::new();
    let role = AgentRoleId::new().to_string();
    let other = AgentRoleId::new().to_string();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let other_ready = Arc::new(Notify::new());
    let events = {
        let other = other.clone();
        let other_ready = other_ready.clone();
        move |State(requests): State<Arc<Mutex<Vec<String>>>>, headers: HeaderMap| {
            let selected = headers[reasonbraid_cli::PRINCIPAL_HEADER]
                .to_str()
                .unwrap()
                .to_owned();
            let gated = selected == other;
            let other_ready = other_ready.clone();
            async move {
                requests.lock().await.push(selected);
                if gated {
                    other_ready.notified().await;
                }
                let body = Body::from_stream(
                    stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(
                        b"event: ready\ndata: {}\n\n",
                    ))])
                    .chain(stream::pending()),
                );
                ([(header::CONTENT_TYPE, "text/event-stream")], body)
            }
        }
    };
    let router = Router::new()
        .route("/v1/messages/events", get(events))
        .route(
            "/v1/messages",
            get(|| async { Json(json!({"messages": [], "next": null})) }),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let directory = fixture.0.join("state");
    let tenant = TenantId::new().to_string();
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    for (name, id) in [("primary", &role), ("same-role", &role), ("other", &other)] {
        state.principals.insert(
            name.into(),
            StoredPrincipal {
                kind: "role".into(),
                id: id.clone(),
                tenant: tenant.clone(),
                server: Some(origin.clone()),
            },
        );
    }
    state.save(&directory).unwrap();
    let before = std::fs::read(directory.join("state.json")).unwrap();

    let assert_ownership = async |alias: &str, owned: bool| {
        let (ok, out, err) = rb_with_input(
            &fixture,
            None,
            &["mailbox", "listener", "status", "--as", alias],
            None,
        )
        .await;
        assert!(ok, "{err}");
        assert_eq!(
            serde_json::from_str::<Value>(&out).unwrap(),
            json!({"owned": owned})
        );
    };
    let assert_stop = async |alias: &str, registration: Option<&str>, requested: bool| {
        let mut args = vec!["mailbox", "listener", "stop", "--as", alias];
        if let Some(registration) = registration {
            args.extend(["--if-registration", registration]);
        }
        let (ok, out, err) = rb_with_input(&fixture, None, &args, None).await;
        assert!(ok, "{err}");
        assert_eq!(
            serde_json::from_str::<Value>(&out).unwrap(),
            json!({"stop_requested": requested})
        );
    };
    let assert_stream = async |alias: &str, owned: bool, managed: bool, stream: Option<&str>| {
        let (ok, out, err) = rb_with_input(
            &fixture,
            None,
            &["mailbox", "listener", "status", "--stream", "--as", alias],
            None,
        )
        .await;
        assert!(ok, "{err}");
        assert_eq!(
            serde_json::from_str::<Value>(&out).unwrap(),
            json!({"owned": owned, "managed": managed, "stream": stream})
        );
    };
    let owner_status = async |alias: &str, stream: bool| {
        let mut args = vec!["mailbox", "listener", "status", "--owner", "--as", alias];
        if stream {
            args.push("--stream");
        }
        let (ok, out, err) = rb_with_input(&fixture, None, &args, None).await;
        assert!(ok, "{err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let launch = |alias: &str, managed: bool| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        if managed {
            command.args(["mailbox", "listener", "run", "--activity", "verbose"]);
        } else {
            command.args(["mailbox", "listen"]);
        }
        let mut child = command
            .args(["--as", alias])
            .env("REASONBRAID_CLI_STATE", &directory)
            .env_remove("REASONBRAID_SERVER")
            .env("NO_PROXY", "127.0.0.1,localhost")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let notices = BufReader::new(child.stdout.take().unwrap()).lines();
        (child, notices)
    };
    let start = async |alias: &str, managed: bool| {
        let (child, mut notices) = launch(alias, managed);
        let ready = tokio::time::timeout(Duration::from_secs(5), notices.next_line())
            .await
            .expect("listener timed out")
            .unwrap()
            .expect("listener ended before subscribing");
        if managed {
            assert_eq!(
                ready,
                "ReasonBraid mailbox connected. 0 waiting on the first page. No more pages."
            );
        } else {
            assert_eq!(
                serde_json::from_str::<Value>(&ready).unwrap()["event"],
                "ready"
            );
        }
        (child, notices)
    };

    tokio::time::timeout(Duration::from_secs(5), assert_ownership("primary", false))
        .await
        .expect("local status should work before the server starts");
    assert_stream("primary", false, false, None).await;
    assert_eq!(
        owner_status("primary", false).await,
        json!({"owned": false, "owner": null})
    );
    assert_stop("primary", None, false).await;
    assert!(!directory.join("listeners").exists());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let (mut owner, _owner_notices) = start("primary", false).await;
    assert_stop("same-role", None, false).await;
    assert_stream("same-role", true, false, None).await;
    assert_ownership("same-role", true).await;
    assert_ownership("other", false).await;
    let selected = owner_status("primary", false).await;
    let held = &selected["owner"];
    let binding = held["binding"].as_str().unwrap();
    let metadata = directory
        .join("listeners")
        .join(binding)
        .join("state.lock")
        .metadata()
        .unwrap();
    assert_eq!(selected["owned"], true);
    assert_eq!(held["lock"]["device"], metadata.dev().to_string());
    assert_eq!(held["lock"]["inode"], metadata.ino().to_string());
    assert!(held["worker"].is_null());
    let alias = owner_status("same-role", true).await;
    assert_eq!(alias["owner"], *held);
    assert_eq!(alias["managed"], false);
    assert!(owner_status("other", true).await["owner"].is_null());
    let (ok, out, err) = tokio::time::timeout(
        Duration::from_secs(5),
        rb_with_input(
            &fixture,
            None,
            &["mailbox", "listener", "run", "--as", "same-role"],
            None,
        ),
    )
    .await
    .expect("duplicate listener should return before subscribing");
    assert!(
        !ok && out.is_empty() && err.contains("mailbox listener ownership"),
        "{err}"
    );
    assert_eq!(
        requests.lock().await.as_slice(),
        std::slice::from_ref(&role)
    );
    // The listener's lock is independent of the mailbox writer lock.
    state.save(&directory).unwrap();

    let (mut independent, mut independent_notices) = launch("other", true);
    tokio::time::timeout(Duration::from_secs(5), async {
        while !requests.lock().await.contains(&other) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("managed listener should open its stream");
    assert_stream("other", true, true, Some("connecting")).await;
    other_ready.notify_one();
    let ready = tokio::time::timeout(Duration::from_secs(5), independent_notices.next_line())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(ready.contains("ReasonBraid mailbox connected."));
    assert_stream("other", true, true, Some("ready")).await;
    let independent_status = owner_status("other", true).await;
    assert_ne!(independent_status["owner"]["binding"], binding);
    assert_eq!(independent_status["stream"], "ready");
    let independent_worker = &independent_status["owner"]["worker"];
    let independent_pid = independent.id().unwrap();
    assert_eq!(independent_worker["pid"], independent_pid);
    let independent_registration =
        uuid::Uuid::parse_str(independent_worker["registration"].as_str().unwrap()).unwrap();
    let image = &independent_worker["image"];
    #[cfg(target_os = "linux")]
    {
        let mapped = std::fs::metadata(format!("/proc/{independent_pid}/exe")).unwrap();
        assert_eq!(
            *image,
            json!({"kind": "executable_file", "device": mapped.dev().to_string(), "inode": mapped.ino().to_string()})
        );
    }
    #[cfg(target_os = "macos")]
    {
        let inspected = std::process::Command::new("dwarfdump")
            .args(["--uuid", env!("CARGO_BIN_EXE_rb")])
            .output()
            .unwrap();
        assert!(inspected.status.success());
        assert_eq!(image["kind"], "mach_o_uuid");
        let loaded = image["uuid"].as_str().unwrap();
        assert!(String::from_utf8_lossy(&inspected.stdout)
            .split_ascii_whitespace()
            .any(|token| token.eq_ignore_ascii_case(loaded)));
    }
    owner.kill().await.unwrap();
    assert_ownership("primary", false).await;
    assert!(owner_status("primary", false).await["owner"].is_null());
    assert_ownership("other", true).await;
    let (mut replacement, _replacement_notices) = start("same-role", true).await;
    let replacement_status = owner_status("primary", false).await;
    let replacement_worker = &replacement_status["owner"]["worker"];
    assert_eq!(replacement_worker["pid"], replacement.id().unwrap());
    assert_ne!(
        replacement_worker["registration"],
        independent_registration.to_string()
    );
    let replacement_registration = replacement_worker["registration"].as_str().unwrap();
    assert_stop(
        "primary",
        independent_worker["registration"].as_str(),
        false,
    )
    .await;
    assert_stream("same-role", true, true, Some("ready")).await;
    assert_stop("primary", Some(replacement_registration), true).await;
    let stopped = tokio::time::timeout(Duration::from_secs(5), replacement.wait())
        .await
        .expect("managed listener did not exit after stop")
        .unwrap();
    assert!(stopped.success());
    assert_stop("same-role", Some(replacement_registration), false).await;
    assert_ownership("primary", false).await;
    assert_stream("same-role", false, false, None).await;
    assert!(owner_status("primary", false).await["owner"].is_null());
    {
        // Simulate the locks of a legacy managed listener taking over a
        // binding whose previous worker left a registration snapshot behind.
        use rustix::fs::{flock, FlockOperation};
        let bound = directory.join("listeners").join(binding);
        assert!(bound.join("managed/worker/state.json").is_file());
        let _legacy_locks = ["state.lock", "managed/state.lock"].map(|name| {
            let file = std::fs::File::open(bound.join(name)).unwrap();
            flock(&file, FlockOperation::NonBlockingLockExclusive).unwrap();
            file
        });
        let legacy = owner_status("primary", true).await;
        assert_eq!(legacy["owned"], true);
        assert_eq!(legacy["managed"], true);
        assert_eq!(legacy["owner"]["lock"], held["lock"]);
        assert!(legacy["owner"]["worker"].is_null());
        assert_stop("primary", Some(replacement_registration), false).await;
    }
    assert_ownership("other", true).await;
    assert!(independent.try_wait().unwrap().is_none());
    let (mut restarted, _restarted_notices) = start("primary", true).await;
    assert_stream("same-role", true, true, Some("ready")).await;
    let restarted_status = owner_status("same-role", false).await;
    let restarted_worker = &restarted_status["owner"]["worker"];
    assert_eq!(restarted_worker["pid"], restarted.id().unwrap());
    assert_ne!(
        restarted_worker["registration"],
        replacement_worker["registration"]
    );
    assert_stop("same-role", Some(replacement_registration), false).await;
    assert_eq!(owner_status("primary", false).await, restarted_status);
    let native_session = "pi:enrolled-session";
    let assert_exit = async |registration: &str, requested: bool| {
        let (ok, out, err) = rb_with_input(
            &fixture,
            None,
            &[
                "mailbox",
                "listener",
                "stop",
                "--as",
                "primary",
                "--session-exit",
                "--if-registration",
                registration,
                "--native-session",
                native_session,
            ],
            None,
        )
        .await;
        assert!(ok, "{err}");
        assert_eq!(
            serde_json::from_str::<Value>(&out).unwrap(),
            json!({"stop_requested": requested})
        );
    };
    let restarted_registration = restarted_worker["registration"].as_str().unwrap();
    assert_exit(replacement_registration, false).await;
    assert!(owner_status("primary", true).await["session_exit"].is_null());
    assert_exit(restarted_registration, true).await;
    assert!(
        tokio::time::timeout(Duration::from_secs(5), restarted.wait())
            .await
            .unwrap()
            .unwrap()
            .success()
    );
    assert_eq!(
        owner_status("primary", true).await["session_exit"],
        json!({"registration": restarted_registration, "native": {"harness": "pi", "session": "enrolled-session"}})
    );
    assert_eq!(
        std::fs::read(
            directory
                .join("listeners")
                .join(binding)
                .join("managed/control/state.json")
        )
        .unwrap(),
        b"stop"
    );

    let _stop_resumed = StopListener {
        state: &directory,
        server: &origin,
        role: "primary",
    };
    let resume_by = async |selector: &str, registration: &str, native: Option<&str>| {
        let mut args = vec![
            "mailbox",
            "listener",
            "start",
            "--as",
            selector,
            "--if-exit-registration",
            registration,
        ];
        if let Some(native) = native {
            args.extend(["--native-session", native]);
        }
        rb_with_input(&fixture, None, &args, None).await
    };
    let resume = async |registration: &str, native: Option<&str>| {
        let (ok, out, err) = resume_by("primary", registration, native).await;
        assert!(ok, "{err}");
        out
    };
    let no_match = "No matching exited mailbox listener to resume.\n";
    assert_eq!(
        resume(replacement_registration, Some(native_session)).await,
        no_match
    );
    for (selector, registration) in [
        (&role, replacement_registration),
        (&other, restarted_registration),
    ] {
        let (ok, out, err) = resume_by(selector, registration, Some(native_session)).await;
        assert!(ok, "{err}");
        assert_eq!(out, no_match);
    }
    let (ok, _, err) = resume_by(&role, restarted_registration, None).await;
    assert!(!ok && err.contains("saved role name"), "{err}");
    let (ok, _, err) = rb(
        &fixture,
        "http://127.0.0.1:9",
        &[
            "mailbox",
            "listener",
            "start",
            "--as",
            &role,
            "--if-exit-registration",
            restarted_registration,
            "--native-session",
            native_session,
        ],
    )
    .await;
    assert!(!ok && err.contains("This connection uses"), "{err}");
    let mut ambiguous = state.clone();
    let mut duplicate_role = ambiguous.principals["primary"].clone();
    duplicate_role.server = Some("http://127.0.0.1:9".into());
    ambiguous
        .principals
        .insert("other-origin".into(), duplicate_role);
    ambiguous.save(&directory).unwrap();
    let (ok, _, err) = resume_by(&role, restarted_registration, Some(native_session)).await;
    assert!(!ok && err.contains("more than one server"), "{err}");
    state.save(&directory).unwrap();
    for different in [
        None,
        Some("pi:replaced-session"),
        Some("dsh:enrolled-session"),
    ] {
        assert_eq!(resume(restarted_registration, different).await, no_match);
        assert!(!owner_status("primary", true).await["owned"]
            .as_bool()
            .unwrap());
    }
    let state_path = directory
        .join("listeners")
        .join(binding)
        .join("managed/session-exit/state.json");
    let bound_exit = std::fs::read(&state_path).unwrap();
    std::fs::write(&state_path, restarted_registration).unwrap();
    assert_eq!(
        owner_status("primary", true).await["session_exit"],
        json!({"registration": restarted_registration})
    );
    assert_eq!(
        resume(restarted_registration, Some(native_session)).await,
        no_match
    );
    std::fs::write(&state_path, bound_exit).unwrap();
    let ((first_ok, first_output, first_error), (second_ok, second_output, second_error)) = {
        use rustix::fs::{flock, FlockOperation};
        let draining_worker =
            std::fs::File::open(directory.join("listeners").join(binding).join("state.lock"))
                .unwrap();
        flock(&draining_worker, FlockOperation::NonBlockingLockExclusive).unwrap();
        let mut resumes = Box::pin(async {
            tokio::join!(
                resume_by(&role, restarted_registration, Some(native_session)),
                resume_by(&role, restarted_registration, Some(native_session))
            )
        });
        assert!(
            tokio::time::timeout(Duration::from_millis(500), &mut resumes)
                .await
                .is_err(),
            "a guarded resume returned before the old worker released its lock"
        );
        drop(draining_worker);
        resumes.await
    };
    assert!(first_ok, "{first_error}");
    assert!(second_ok, "{second_error}");
    assert!(
        first_output.contains("Mailbox listener ready.")
            || second_output.contains("Mailbox listener ready.")
    );
    let resumed_status = owner_status("same-role", true).await;
    assert!(resumed_status["session_exit"].is_null());
    assert_eq!(resumed_status["stream"], "ready");
    let resumed_registration = resumed_status["owner"]["worker"]["registration"]
        .as_str()
        .unwrap();
    assert_ne!(resumed_registration, restarted_registration);
    assert_eq!(
        resume(restarted_registration, Some(native_session)).await,
        no_match
    );
    assert_exit(resumed_registration, true).await;
    {
        use rustix::fs::{flock, FlockOperation};
        let supervisor_lock = std::fs::File::open(
            directory
                .join("listeners")
                .join(binding)
                .join("supervisor/state.lock"),
        )
        .unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            while flock(&supervisor_lock, FlockOperation::NonBlockingLockExclusive).is_err() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the resumed supervisor did not release its lease");
        let mut resume_during_stop = Box::pin(resume(resumed_registration, Some(native_session)));
        assert!(
            tokio::time::timeout(Duration::from_millis(500), &mut resume_during_stop)
                .await
                .is_err(),
            "a guarded resume returned while the prior supervisor still held its lease"
        );
        assert_stop("primary", None, true).await;
        assert_eq!(resume_during_stop.await, no_match);
    }
    assert_eq!(
        resume(resumed_registration, Some(native_session)).await,
        no_match
    );
    assert!(owner_status("primary", true).await["session_exit"].is_null());
    // An older supervisor can replace the worker without clearing an exit record.
    std::fs::write(
        directory
            .join("listeners")
            .join(binding)
            .join("managed/session-exit/state.json"),
        restarted_registration,
    )
    .unwrap();
    assert!(owner_status("primary", true).await["session_exit"].is_null());
    assert_stream("primary", false, false, None).await;
    independent.kill().await.unwrap();
    assert_eq!(
        *requests.lock().await,
        [role.clone(), other, role.clone(), role.clone(), role]
    );
    assert_eq!(std::fs::read(directory.join("state.json")).unwrap(), before);
    server.abort();
    let _ = server.await;

    let (mut offline, mut notices) = launch("primary", true);
    let reconnecting = tokio::time::timeout(Duration::from_secs(5), notices.next_line())
        .await
        .expect("offline listener should report reconnecting")
        .unwrap()
        .unwrap();
    assert_eq!(
        reconnecting,
        "ReasonBraid mailbox disconnected. Reconnecting."
    );
    assert_stream("same-role", true, true, Some("reconnecting")).await;
    assert_stop("same-role", None, true).await;
    let stopped = tokio::time::timeout(Duration::from_secs(5), offline.wait())
        .await
        .expect("offline listener did not exit after stop")
        .unwrap();
    assert!(stopped.success());
    assert_ownership("primary", false).await;
}

#[tokio::test]
async fn role_listener_stop_preserving_start_requires_the_exact_binding() {
    use axum::body::Body;
    use futures_util::{stream, StreamExt};
    use std::sync::atomic::{AtomicUsize, Ordering};

    let fixture = Fixture::new();
    let directory = fixture.0.join("state");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let _stop_listener = StopListener {
        state: &directory,
        server: &origin,
        role: "trial",
    };
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "trial".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: AgentRoleId::new().to_string(),
            tenant: TenantId::new().to_string(),
            server: Some(origin.clone()),
        },
    );
    state.save(&directory).unwrap();
    let (ok, output, error) = rb(
        &fixture,
        &origin,
        &["mailbox", "listener", "health", "--as=trial"],
    )
    .await;
    assert!(ok, "{error}");
    let observation: Value = serde_json::from_str(&output).unwrap();
    let binding = observation["binding"].as_str().unwrap();

    let other = "0".repeat(64);
    assert_ne!(other, binding);
    for rejected in [
        vec!["start", "--preserve-stop", "--if-binding", &other],
        vec![
            "start",
            "--foreground",
            "--preserve-stop",
            "--if-binding",
            &other,
        ],
        vec![
            "supervise",
            "--detached",
            "--preserve-stop",
            "--if-binding",
            &other,
        ],
    ] {
        let mut arguments = vec!["mailbox", "listener", "--as=trial"];
        arguments.extend(rejected);
        let (ok, output, error) =
            tokio::time::timeout(Duration::from_secs(8), rb(&fixture, &origin, &arguments))
                .await
                .expect("a stale binding must be refused without starting a worker");
        assert!(
            !ok && output.is_empty() && error.contains("no longer matches the expected binding"),
            "{output}: {error}"
        );
    }
    let (ok, _, error) = rb(
        &fixture,
        &origin,
        &[
            "mailbox",
            "listener",
            "run",
            "--as=trial",
            "--supervised-by",
            "stale-generation",
        ],
    )
    .await;
    assert!(!ok && error.contains("supervisor lease changed"), "{error}");
    assert!(!directory.join("listeners").exists());

    let subscriptions = Arc::new(AtomicUsize::new(0));
    let router = Router::new()
        .route(
            "/v1/messages/events",
            get(|State(count): State<Arc<AtomicUsize>>| async move {
                count.fetch_add(1, Ordering::SeqCst);
                let ready =
                    Ok::<_, std::io::Error>(Bytes::from_static(b"event: ready\ndata: {}\n\n"));
                let body = Body::from_stream(stream::iter([ready]).chain(stream::pending()));
                ([(header::CONTENT_TYPE, "text/event-stream")], body)
            }),
        )
        .route(
            "/v1/messages/metadata",
            get(|| async { Json(json!({"messages": [], "next": null})) }),
        )
        .with_state(subscriptions.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let recover = [
        "mailbox",
        "listener",
        "start",
        "--as=trial",
        "--preserve-stop",
        "--if-binding",
        binding,
    ];
    let mut foreground = recover.to_vec();
    foreground.push("--foreground");
    let mut owned = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"))
        .args(&foreground)
        .env("REASONBRAID_CLI_STATE", &directory)
        .env("REASONBRAID_SERVER", &origin)
        .env("NO_PROXY", "127.0.0.1,localhost")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            assert!(owned.try_wait().unwrap().is_none());
            let (ok, output, error) = rb(
                &fixture,
                &origin,
                &["mailbox", "listener", "status", "--as=trial", "--stream"],
            )
            .await;
            assert!(ok, "{error}");
            let report: Value = serde_json::from_str(&output).unwrap();
            if report["stream"] == "ready" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .expect("the owned listener did not become ready");
    let (ok, output, error) = rb(&fixture, &origin, &recover).await;
    assert!(
        ok && output.contains("Mailbox listener ready"),
        "{output}: {error}"
    );
    assert_eq!(subscriptions.load(Ordering::SeqCst), 1);

    let (ok, _, error) = rb(
        &fixture,
        &origin,
        &["mailbox", "listener", "stop", "--as=trial"],
    )
    .await;
    assert!(ok, "{error}");
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let (ok, output, error) = rb(
                &fixture,
                &origin,
                &["mailbox", "listener", "status", "--as=trial", "--owner"],
            )
            .await;
            assert!(ok, "{error}");
            let report: Value = serde_json::from_str(&output).unwrap();
            if report["owned"] == false && report["supervisor_gap"].is_null() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .expect("the fixture listener did not release its ownership");
    assert!(tokio::time::timeout(Duration::from_secs(8), owned.wait())
        .await
        .expect("the foreground supervisor did not exit after stop")
        .unwrap()
        .success());
    for mode in [recover.as_slice(), foreground.as_slice()] {
        let (ok, output, error) = rb(&fixture, &origin, mode).await;
        assert!(
            ok && output.contains("Mailbox listener is stopped"),
            "{output}: {error}"
        );
    }
    assert_eq!(subscriptions.load(Ordering::SeqCst), 1);
    server.abort();
}

#[tokio::test]
async fn role_listener_supervisor_recovers_its_worker_and_honors_stop() {
    use axum::body::Body;
    use futures_util::{stream, StreamExt};
    use rustix::process::{kill_process, Pid, Signal};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncBufReadExt, BufReader};

    let fixture = Fixture::new();
    let directory = fixture.0.join("state");
    let role = AgentRoleId::new().to_string();
    let requests = Arc::new(AtomicUsize::new(0));
    let inbox_reads = Arc::new(AtomicUsize::new(0));
    let change = Arc::new(tokio::sync::Notify::new());
    let events = {
        let role = role.clone();
        let change = change.clone();
        move |State(requests): State<Arc<AtomicUsize>>, headers: HeaderMap| {
            assert_eq!(headers[reasonbraid_cli::PRINCIPAL_HEADER], role.as_str());
            let change = change.clone();
            async move {
                requests.fetch_add(1, Ordering::SeqCst);
                let ready =
                    Ok::<_, std::io::Error>(Bytes::from_static(b"event: ready\ndata: {}\n\n"));
                let changed = stream::once(async move {
                    change.notified().await;
                    Ok(Bytes::from(format!(
                        "{UNREAD_REMINDER_FRAME}event: mailbox_changed\ndata: {{}}\n\n"
                    )))
                });
                let body = Body::from_stream(
                    stream::iter([ready])
                        .chain(changed)
                        .chain(stream::pending()),
                );
                ([(header::CONTENT_TYPE, "text/event-stream")], body)
            }
        }
    };
    let inbox = {
        let inbox_reads = inbox_reads.clone();
        move || {
            let inbox_reads = inbox_reads.clone();
            async move {
                let read = inbox_reads.fetch_add(1, Ordering::SeqCst);
                let messages = if read == 1 {
                    json!([])
                } else {
                    json!([{"message_id": "msg_fixture", "body": "Private fixture body"}])
                };
                Json(json!({
                    "messages": messages,
                    "next": null,
                }))
            }
        }
    };
    let router = Router::new()
        .route("/v1/messages/events", get(events))
        .route("/v1/messages", get(inbox))
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "trial".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role,
            tenant: TenantId::new().to_string(),
            server: Some(origin.clone()),
        },
    );
    state.save(&directory).unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    let launch = || {
        tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"))
            .args(["mailbox", "listener", "supervise", "--as", "trial"])
            .env("REASONBRAID_CLI_STATE", &directory)
            .env_remove("REASONBRAID_SERVER")
            .env("NO_PROXY", "127.0.0.1,localhost")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    };
    let next_notice =
        async |lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>| {
            tokio::time::timeout(Duration::from_secs(8), lines.next_line())
                .await
                .expect("supervisor did not report activity")
                .unwrap()
                .expect("supervisor closed its output")
        };
    let worker_pid = |supervisor: u32| {
        let child = std::process::Command::new("pgrep")
            .args(["-P", &supervisor.to_string()])
            .output()
            .unwrap();
        assert!(child.status.success());
        let pid = String::from_utf8(child.stdout)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        Pid::from_raw(pid).unwrap()
    };
    let ready_notice = "ReasonBraid mailbox connected. 1 waiting.";
    let mut supervisor = launch();
    let supervisor_id = supervisor.id().unwrap();
    let supervisor_pid = Pid::from_raw(i32::try_from(supervisor_id).unwrap()).unwrap();
    let mut notices = BufReader::new(supervisor.stdout.take().unwrap()).lines();
    assert_eq!(next_notice(&mut notices).await, ready_notice);
    let first = worker_pid(supervisor_id);
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "listener", "health", "--as", "trial"],
        None,
    )
    .await;
    assert!(ok, "{err}");
    let supervision = serde_json::from_str::<Value>(&out).unwrap()["supervision"].clone();
    assert_eq!(supervision["state"], "supervised");
    let mut followers = Vec::new();
    for (level, format, expected, reminder, updated) in [
        (
            "quiet",
            None,
            "ReasonBraid mail is waiting.",
            "ReasonBraid unread mail is waiting.",
            None,
        ),
        (
            "normal",
            None,
            ready_notice,
            "ReasonBraid reminder. Older unread mail is waiting.",
            Some("ReasonBraid mailbox updated. 0 waiting."),
        ),
        (
            "verbose",
            None,
            "ReasonBraid mailbox connected. 1 waiting on the first page. No more pages.",
            "ReasonBraid reminder. Mail received before 2026-12-06 17:30:00 UTC is still unread.",
            Some("ReasonBraid mailbox updated. 0 waiting on the first page. No more pages."),
        ),
        (
            "normal",
            Some("--json"),
            r#"{"activity":{"severity":"info","text":"ReasonBraid mailbox connected. 1 waiting."}}"#,
            r#"{"activity":{"severity":"info","text":"ReasonBraid reminder. Older unread mail is waiting."}}"#,
            Some(
                r#"{"activity":{"severity":"info","text":"ReasonBraid mailbox updated. 0 waiting."}}"#,
            ),
        ),
        (
            "quiet",
            Some("--events"),
            r#"{"activity":{"severity":"info","text":"ReasonBraid mail is waiting."},"event":"ready"}"#,
            r#"{"activity":{"severity":"info","text":"ReasonBraid unread mail is waiting."},"event":"unread_reminder"}"#,
            Some(r#"{"event":"mailbox_changed"}"#),
        ),
    ] {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command.args([
            "mailbox",
            "listener",
            "follow",
            "--as",
            "trial",
            "--activity",
            level,
        ]);
        if let Some(format) = format {
            command.arg(format);
        }
        let mut follower = command
            .env("REASONBRAID_CLI_STATE", &directory)
            .env_remove("REASONBRAID_SERVER")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(follower.stdout.take().unwrap()).lines();
        assert_eq!(next_notice(&mut lines).await, expected);
        followers.push((follower, lines, format, expected, reminder, updated));
    }
    assert_eq!(requests.load(Ordering::SeqCst), 1);
    assert_eq!(inbox_reads.load(Ordering::SeqCst), 1);
    let (ok, _, err) = tokio::time::timeout(
        Duration::from_secs(5),
        rb_with_input(
            &fixture,
            None,
            &["mailbox", "listener", "supervise", "--as", "trial"],
            None,
        ),
    )
    .await
    .expect("a duplicate supervisor must return without streaming");
    assert!(!ok && err.contains("mailbox supervisor ownership"), "{err}");

    change.notify_one();
    assert_eq!(
        next_notice(&mut notices).await,
        "ReasonBraid reminder. Older unread mail is waiting."
    );
    assert_eq!(
        next_notice(&mut notices).await,
        "ReasonBraid mailbox updated. 0 waiting."
    );
    for (_, lines, _, _, reminder, updated) in &mut followers {
        assert_eq!(next_notice(lines).await, *reminder);
        if let Some(updated) = updated {
            assert_eq!(next_notice(lines).await, *updated);
        }
    }

    let managed_directory = directory
        .join("listeners")
        .read_dir()
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join("managed");
    let snapshot = managed_directory.join("activity/state.json");
    let first_snapshot = std::fs::read(&snapshot).unwrap();
    let status = async || {
        let (ok, output, error) = rb_with_input(
            &fixture,
            None,
            &[
                "mailbox", "listener", "status", "--as", "trial", "--stream", "--owner",
            ],
            None,
        )
        .await;
        assert!(ok, "{error}");
        serde_json::from_str::<Value>(&output).unwrap()
    };
    let wait_for_gap = async || {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let report = status().await;
                if !report["owned"].as_bool().unwrap() && report["supervisor_gap"].is_object() {
                    return report["supervisor_gap"].clone();
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the worker released the binding without losing its supervisor")
    };
    let native_session = "pi:enrolled-session";
    let assert_gap_stop = async |gap: &Value, requested| {
        let (ok, output, error) = rb_with_input(
            &fixture,
            None,
            &[
                "mailbox",
                "listener",
                "stop",
                "--as",
                "trial",
                "--session-exit",
                "--native-session",
                native_session,
                "--if-supervisor-generation",
                gap["generation"].as_str().unwrap(),
                "--if-last-worker-registration",
                gap["last_worker_registration"].as_str().unwrap(),
            ],
            None,
        )
        .await;
        assert!(ok, "{error}");
        assert_eq!(
            serde_json::from_str::<Value>(&output).unwrap(),
            json!({"stop_requested": requested})
        );
    };
    let first_registration = status().await["owner"]["worker"]["registration"].clone();
    assert_eq!(supervision["worker_registration"], first_registration);
    kill_process(supervisor_pid, Signal::STOP).unwrap();
    kill_process(first, Signal::KILL).unwrap();
    let first_gap = wait_for_gap().await;
    assert_eq!(first_gap["last_worker_registration"], first_registration);
    assert_eq!(
        supervision["supervisor_generation"],
        first_gap["generation"]
    );
    kill_process(supervisor_pid, Signal::CONT).unwrap();
    assert_eq!(
        next_notice(&mut notices).await,
        "ReasonBraid mailbox worker exited unexpectedly. Restarting."
    );
    // Model an observer sampling the registration as the replacement starts.
    let observer = std::fs::File::open(managed_directory.join("state.lock")).unwrap();
    rustix::fs::flock(&observer, rustix::fs::FlockOperation::NonBlockingLockShared).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while std::fs::read(&snapshot).unwrap() == first_snapshot {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("replacement did not initialize its activity feed");
    tokio::time::sleep(Duration::from_millis(5)).await;
    drop(observer);
    assert_eq!(next_notice(&mut notices).await, ready_notice);
    let replacement = worker_pid(supervisor_id);
    assert_ne!(replacement, first);
    assert_gap_stop(&first_gap, false).await;
    assert!(status().await["session_exit"].is_null());
    for (follower, lines, format, expected, _, _) in &mut followers {
        if *format == Some("--events") {
            assert_eq!(next_notice(lines).await, r#"{"event":"unavailable"}"#);
        }
        assert_eq!(next_notice(lines).await, *expected);
        follower.kill().await.unwrap();
    }
    assert_eq!(requests.load(Ordering::SeqCst), 2);
    assert_eq!(inbox_reads.load(Ordering::SeqCst), 3);

    // Hold our supervisor so stop lands after worker loss and before recovery.
    let replacement_registration = status().await["owner"]["worker"]["registration"].clone();
    kill_process(supervisor_pid, Signal::STOP).unwrap();
    kill_process(replacement, Signal::KILL).unwrap();
    let second_gap = wait_for_gap().await;
    assert_eq!(second_gap["generation"], first_gap["generation"]);
    assert_eq!(
        second_gap["last_worker_registration"],
        replacement_registration
    );
    assert_ne!(second_gap, first_gap);
    assert_gap_stop(&first_gap, false).await;
    assert_gap_stop(&second_gap, true).await;
    assert_gap_stop(&second_gap, true).await;
    assert_eq!(
        status().await["session_exit"],
        json!({
            "registration": second_gap["generation"], "native": {"harness": "pi", "session": "enrolled-session"},
        })
    );
    kill_process(supervisor_pid, Signal::CONT).unwrap();
    let exit = tokio::time::timeout(Duration::from_secs(5), supervisor.wait())
        .await
        .expect("supervisor did not stop")
        .unwrap();
    assert!(exit.success());
    assert_eq!(requests.load(Ordering::SeqCst), 2);

    let recover = async || {
        let (ok, output, error) = rb_with_input(
            &fixture,
            None,
            &[
                "mailbox",
                "listener",
                "start",
                "--as",
                "trial",
                "--preserve-stop",
            ],
            None,
        )
        .await;
        assert!(ok, "{error}");
        output
    };
    let stopped_notice =
        "Mailbox listener is stopped. Use rb mailbox listener start to resume it.\n";
    assert_eq!(recover().await, stopped_notice);
    assert_eq!(requests.load(Ordering::SeqCst), 2);
    let (ok, _, error) = rb_with_input(
        &fixture,
        None,
        &[
            "mailbox",
            "listener",
            "start",
            "--as",
            "trial",
            "--preserve-stop",
            "--if-exit-registration",
            second_gap["generation"].as_str().unwrap(),
        ],
        None,
    )
    .await;
    assert!(!ok && error.contains("cannot be used with"), "{error}");

    let resume = async |native: &str| {
        let (ok, output, error) = rb_with_input(
            &fixture,
            None,
            &[
                "mailbox",
                "listener",
                "start",
                "--as",
                "trial",
                "--if-exit-registration",
                second_gap["generation"].as_str().unwrap(),
                "--native-session",
                native,
            ],
            None,
        )
        .await;
        assert!(ok, "{error}");
        output
    };
    assert_eq!(
        resume("pi:unrelated-session").await,
        "No matching exited mailbox listener to resume.\n"
    );
    let _stop_resumed = StopListener {
        state: &directory,
        server: &origin,
        role: "trial",
    };
    assert_eq!(resume(native_session).await, "Mailbox listener ready.\n");
    let resumed = status().await;
    assert!(resumed["session_exit"].is_null());
    assert_ne!(
        resumed["owner"]["worker"]["registration"],
        replacement_registration
    );
    assert_gap_stop(&second_gap, false).await;
    let (ok, _, error) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "listener", "stop", "--as", "trial"],
        None,
    )
    .await;
    assert!(ok, "{error}");
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let report = status().await;
            if report["owned"] == false && report["supervisor_gap"].is_null() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the resumed listener and supervisor did not stop");
    assert_eq!(recover().await, stopped_notice);
    assert_eq!(status().await["owned"], false);

    let mut supervisor = launch();
    let mut notices = BufReader::new(supervisor.stdout.take().unwrap()).lines();
    assert_eq!(next_notice(&mut notices).await, ready_notice);
    supervisor.kill().await.unwrap();
    // Only the child can close this pipe now that its supervisor is gone.
    let remaining = tokio::time::timeout(Duration::from_secs(5), notices.next_line())
        .await
        .expect("worker outlived its supervisor lease")
        .unwrap();
    assert_eq!(remaining, None);
    assert_eq!(requests.load(Ordering::SeqCst), 4);
    assert_eq!(recover().await, "Mailbox listener ready.\n");
    assert_eq!(status().await["stream"], "ready");
    assert_eq!(recover().await, "Mailbox listener ready.\n");
    assert_eq!(requests.load(Ordering::SeqCst), 5);
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_cli_uses_the_callers_ignored_worktree_storage() {
    use axum::body::Body;
    use futures_util::{stream, StreamExt};

    let fixture = Fixture::new();
    let worktree = fixture.0.join("caller");
    let cwd = worktree.join("src/work");
    let nested = worktree.join("vendor/nested");
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::create_dir_all(nested.join(".git")).unwrap();
    let git = std::process::Command::new("git")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .args(["init", "--quiet", "--template=", "--"])
        .arg(&worktree)
        .output()
        .unwrap();
    assert!(
        git.status.success(),
        "{}",
        String::from_utf8_lossy(&git.stderr)
    );
    std::fs::write(worktree.join(".gitignore"), ".cache/\n").unwrap();

    let role = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let requests: Requests = Arc::default();
    let binding = json!({"principal_id":role,"tenant_id":tenant,"name":"caller-project"});
    let identity_requests = requests.clone();
    let router = Router::new()
        .route("/v1/messages", get(role_inbox))
        .route(
            "/v1/messages/metadata",
            get(
                |State(requests): State<Requests>, headers: HeaderMap| async move {
                    requests.lock().await.push((
                        headers[reasonbraid_cli::PRINCIPAL_HEADER]
                            .to_str()
                            .unwrap()
                            .into(),
                        json!("metadata"),
                    ));
                    Json(json!({"messages": [], "next": null}))
                },
            ),
        )
        .route(
            "/v1/messages/identity",
            get(move |headers: HeaderMap| {
                let binding = binding.clone();
                let requests = identity_requests.clone();
                async move {
                    requests.lock().await.push((
                        headers[reasonbraid_cli::PRINCIPAL_HEADER]
                            .to_str()
                            .unwrap()
                            .into(),
                        json!("identity"),
                    ));
                    Json(binding)
                }
            }),
        )
        .route(
            "/v1/messages/events",
            get(|| async {
                let ready =
                    Ok::<_, std::io::Error>(Bytes::from_static(b"event: ready\ndata: {}\n\n"));
                (
                    [(header::CONTENT_TYPE, "text/event-stream")],
                    Body::from_stream(stream::iter([ready]).chain(stream::pending())),
                )
            }),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let link = format!("{origin}/onboarding?tenant_id={tenant}");
    let input = format!("{role}\n");
    let connect = ["mailbox", "connect", &link];
    let cli = |location: &std::path::Path, state: &std::path::Path| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
        command
            .current_dir(location)
            .env("REASONBRAID_CLI_STATE", state)
            .env_remove("REASONBRAID_SERVER");
        command
    };
    let ignored = std::path::Path::new(".cache/reasonbraid");
    let visible = std::path::Path::new("visible-state");
    let (ok, out, err) = run_rb(cli(&cwd, visible), &connect, Some(&input)).await;
    assert!(
        !ok && out.is_empty() && err.contains("ignored directory"),
        "{err}"
    );
    assert!(!worktree.join(visible).exists());
    let outside = fixture.0.join("outside");
    let (ok, out, err) = run_rb(cli(&cwd, &outside), &connect, Some(&input)).await;
    assert!(
        !ok && out.is_empty() && err.contains("outside the current repository"),
        "{err}"
    );
    assert!(!outside.exists());
    let nested_state = std::path::Path::new("vendor/nested/.cache/state");
    let (ok, out, err) = run_rb(cli(&cwd, nested_state), &connect, Some(&input)).await;
    assert!(
        !ok && out.is_empty() && err.contains("different Git worktree"),
        "{err}"
    );
    assert!(!nested.join(".cache").exists());
    assert!(requests.lock().await.is_empty());

    let (ok, out, err) = run_rb(cli(&cwd, ignored), &connect, Some(&input)).await;
    assert!(ok && out.contains("Connected caller-project"), "{err}");
    assert!(!cwd.join(ignored).exists());
    let store = worktree.join(ignored).join("state.json");
    let saved = std::fs::read(&store).unwrap();
    let inbox = run_rb(cli(&worktree, ignored), &["mailbox", "inbox"], None).await;
    let wait = run_rb(
        cli(&cwd, ignored),
        &["mailbox", "wait", "--seconds", "4"],
        None,
    )
    .await;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let (stopped, response, error) =
            run_rb(cli(&cwd, ignored), &["mailbox", "listener", "stop"], None).await;
        assert!(stopped, "{error}");
        assert_eq!(
            serde_json::from_str::<Value>(&response).unwrap()["stop_requested"],
            true
        );
        tokio::time::timeout(Duration::from_secs(8), async {
            loop {
                let (ok, output, error) = run_rb(
                    cli(&cwd, ignored),
                    &["mailbox", "listener", "status", "--owner"],
                    None,
                )
                .await;
                assert!(ok, "{error}");
                let report: Value = serde_json::from_str(&output).unwrap();
                if report["owned"] == false && report["supervisor_gap"].is_null() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        })
        .await
        .expect("the worktree's listener did not release its ownership");
    }
    for (ok, out, err) in [inbox, wait] {
        assert!(ok && out.contains("Can we build now?"), "{err}");
    }
    assert_eq!(std::fs::read(&store).unwrap(), saved);
    let requests = requests.lock().await;
    assert!(requests.iter().all(|(principal, _)| principal == &role));
    assert_eq!(requests.first().unwrap().1, json!("identity"));
    assert_eq!(
        requests
            .iter()
            .map(|(_, event)| event.as_str().unwrap())
            .filter(|event| *event != "identity")
            .collect::<Vec<_>>(),
        [
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            "metadata",
            "limit=20",
            "limit=20",
        ]
    );
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_exact_message_actions_use_the_saved_role() {
    let fixture = Fixture::new();
    let role = AgentRoleId::new().to_string();
    let requests: Requests = Arc::default();
    let action = |State(requests): State<Requests>,
                  Path((message, action)): Path<(String, String)>,
                  OriginalUri(uri): OriginalUri,
                  headers: HeaderMap,
                  body: Bytes| async move {
        assert!(body.is_empty());
        let query = uri.query();
        let record = json!([message, action, query]);
        let mut requests = requests.lock().await;
        let replayed = requests.iter().any(|entry| entry.1 == record);
        requests.push((
            headers[reasonbraid_cli::PRINCIPAL_HEADER]
                .to_str()
                .unwrap()
                .into(),
            record,
        ));
        let at = "2026-12-02T15:00:00+00:00";
        match (message.as_str(), action.as_str()) {
            ("msg_missing", _) => (
                StatusCode::NOT_FOUND,
                Json(json!({"code":"not_found","message":"no message in this mailbox"})),
            ),
            ("msg_unread", "ack") if query != Some("allow_unread=true") => (
                StatusCode::CONFLICT,
                Json(
                    json!({"code":"invalid_transition","message":"Read the message before acknowledging it or explicitly allow an unread acknowledgement."}),
                ),
            ),
            (_, "open") => (
                StatusCode::OK,
                Json(
                    json!({"message_id":message,"opened_at":at,"read_receipt_shared":false,"replayed":replayed}),
                ),
            ),
            (_, "ack") => (
                StatusCode::OK,
                Json(
                    json!({"message_id":message,"acknowledged_at":at,"state":"acknowledged","replayed":replayed}),
                ),
            ),
            (_, "read-acknowledged") => {
                let returned = if message == "msg_mismatch" {
                    "msg_other"
                } else {
                    &message
                };
                (
                    StatusCode::OK,
                    Json(
                        json!({"message_id":returned,"sender_id":"sender","kind":"question","body":"First line\nSecond line\x1b","acknowledged_at":at}),
                    ),
                )
            }
            _ => panic!("unexpected action"),
        }
    };
    let router = Router::new()
        .route("/v1/messages/{message}/{action}", post(action))
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let directory = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "caller".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&directory).unwrap();
    let before = std::fs::read(directory.join("state.json")).unwrap();
    let message = "msg_exact/%?#";
    for (args, reason) in [
        (vec!["mailbox", "open", ".."], "Copy a message ID"),
        (
            vec!["mailbox", "ack", message, "--server", "http://127.0.0.1:9"],
            "This connection uses",
        ),
    ] {
        let (ok, out, err) = rb_with_input(&fixture, None, &args, None).await;
        assert!(!ok && out.is_empty() && err.contains(reason), "{err}");
    }
    assert!(requests.lock().await.is_empty());
    let (ok, out, err) = rb_with_input(&fixture, None, &["mailbox", "open", message], None).await;
    assert!(ok && out.contains("Opening time kept private"), "{err}");
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "open", message, "--json"],
        None,
    )
    .await;
    assert!(ok, "{err}");
    let response: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(response["message_id"], message);
    assert_eq!(response["read_receipt_shared"], false);
    assert_eq!(response["replayed"], true);
    let (ok, out, err) = rb_with_input(&fixture, None, &["mailbox", "ack", message], None).await;
    assert!(ok && out.starts_with("Acknowledged msg_exact"), "{err}");
    let (ok, out, err) = rb_with_input(&fixture, None, &["mailbox", "ack", message], None).await;
    assert!(
        ok && out.starts_with("Already acknowledged msg_exact"),
        "{err}"
    );
    let (ok, out, err) =
        rb_with_input(&fixture, None, &["mailbox", "ack", "msg_missing"], None).await;
    assert!(
        !ok && out.is_empty() && err.contains("404 not_found"),
        "{err}"
    );
    let (ok, out, err) =
        rb_with_input(&fixture, None, &["mailbox", "ack", "msg_unread"], None).await;
    assert!(
        !ok && out.is_empty() && err.contains("409 invalid_transition"),
        "{err}"
    );
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "ack", "msg_unread", "--allow-unread"],
        None,
    )
    .await;
    assert!(ok && out.starts_with("Acknowledged msg_unread"), "{err}");
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "read-acknowledged", message, "--as", "caller"],
        None,
    )
    .await;
    assert!(
        ok && out.starts_with("Acknowledged at 2026-12-02T15:00:00+00:00"),
        "{err}"
    );
    assert!(
        out.contains("  First line\n  Second line\\u{1b}\n"),
        "{out}"
    );
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "read-acknowledged", message, "--json"],
        None,
    )
    .await;
    assert!(ok, "{err}");
    let recovered: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(recovered["message_id"], message);
    assert_eq!(recovered["body"], "First line\nSecond line\x1b");
    for (id, reason) in [
        ("msg_missing", "404 not_found"),
        ("msg_mismatch", "a different message"),
    ] {
        let (ok, out, err) =
            rb_with_input(&fixture, None, &["mailbox", "read-acknowledged", id], None).await;
        assert!(!ok && out.is_empty() && err.contains(reason), "{err}");
    }
    assert_eq!(std::fs::read(directory.join("state.json")).unwrap(), before);
    assert_eq!(
        *requests.lock().await,
        [
            (message, "open", None),
            (message, "open", None),
            (message, "ack", None),
            (message, "ack", None),
            ("msg_missing", "ack", None),
            ("msg_unread", "ack", None),
            ("msg_unread", "ack", Some("allow_unread=true")),
            (message, "read-acknowledged", None),
            (message, "read-acknowledged", None),
            ("msg_missing", "read-acknowledged", None),
            ("msg_mismatch", "read-acknowledged", None),
        ]
        .map(|(message, action, query)| (role.clone(), json!([message, action, query])))
    );
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_send_recovers_privately_after_the_peer_name_moves() {
    let fixture = Fixture::new();
    let role = AgentRoleId::new().to_string();
    let recipient = AgentRoleId::new().to_string();
    let other = AgentRoleId::new().to_string();
    let requests: Requests = Arc::default();
    let directory = json!({"peers":[
        {"role_id":recipient,"name":"parser","display_label":"Parser agent","online":true},
        {"role_id":other,"name":"parser-helper","display_label":"parser"}
    ]});
    let router = Router::new()
        .route(
            "/v1/directory/mailbox-peers",
            get(move |State(requests): State<Requests>, headers: HeaderMap| {
                let mut directory = directory.clone();
                async move {
                    let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                    let mut seen = requests.lock().await;
                    if seen.iter().any(|(_, entry)| entry.is_object()) {
                        directory["peers"][0]["display_label"] = json!("Old parser agent");
                        directory["peers"][1]["display_label"] = json!("Parser agent");
                    }
                    seen.push((sender.into(), json!("directory")));
                    Json(directory)
                }
            }),
        )
        .route(
            "/v1/messages",
            post(|State(requests): State<Requests>, headers: HeaderMap, Json(body): Json<Value>| async move {
                let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap().to_owned();
                let mut requests = requests.lock().await;
                let prior = requests.iter().filter(|(_, entry)| entry.is_object()).count();
                let replayed = requests.iter().any(|(_, entry)| entry == &body);
                requests.push((sender.clone(),body.clone()));
                if body["body"] == "Refuse this" {
                    return (StatusCode::FORBIDDEN, Json(json!({"code":"recipient_refuses","message":"This peer refuses the message"})));
                }
                if prior < 2 {
                    return (StatusCode::BAD_GATEWAY, Json(json!({
                        "code":"unavailable",
                        "message":format!("lost receipt for {} with key {}", body["recipient_role"], body["idempotency_key"])
                    })));
                }
                let mut receipt = json!({
                    "message_id":if replayed {"msg_original"} else {"msg_fresh"},
                    "sender_id":sender,"recipient_role":body["recipient_role"],
                    "kind":body["kind"],"reply_to":null,"state":"queued"
                });
                let status = if replayed {
                    receipt["replayed"] = json!(true);
                    StatusCode::OK
                } else {
                    StatusCode::CREATED
                };
                (status,Json(receipt))
            }),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let state_dir = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "caller".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&state_dir).unwrap();
    let before = std::fs::read(state_dir.join("state.json")).unwrap();

    for (name, reason) in [
        ("unknown", "No visible peer"),
        ("parser", "More than one peer"),
    ] {
        let (ok, out, err) =
            rb_with_input(&fixture, None, &["mailbox", "send", name, "Status?"], None).await;
        assert!(!ok && out.is_empty() && err.contains(reason), "{err}");
    }
    assert_eq!(requests.lock().await.len(), 2);

    let text = "Can you build?\nMerci.";
    let args = [
        "mailbox",
        "send",
        "Parser agent",
        text,
        "--kind",
        "question",
    ];
    let (ok, out, err) = rb_with_input(&fixture, None, &args, None).await;
    assert!(
        !ok && out.is_empty() && err.contains("Could not confirm the send"),
        "{err}"
    );
    let original = requests.lock().await[3].1.clone();
    let key = original["idempotency_key"].as_str().unwrap();
    assert!(uuid::Uuid::parse_str(key).is_ok());
    let retry_id = err
        .split_once("rb mailbox retry-send ")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    assert!(uuid::Uuid::parse_str(retry_id).is_ok());
    for private in [role.as_str(), recipient.as_str(), key, text] {
        assert!(!err.contains(private), "{err}");
    }
    assert_eq!(
        original,
        json!({"recipient_role":recipient,"body":text,"kind":"question","idempotency_key":key})
    );

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "retry-send", retry_id, "Different text"],
        None,
    )
    .await;
    assert!(!ok && out.is_empty() && err.contains("exact text"), "{err}");
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "retry-send", retry_id, "--as", &other],
        Some(text),
    )
    .await;
    assert!(
        !ok && out.is_empty() && err.contains("No current direct-send retry"),
        "{err}"
    );
    assert_eq!(requests.lock().await.len(), 4);

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "retry-send", retry_id],
        Some(text),
    )
    .await;
    assert!(
        !ok && out.is_empty() && err.contains(retry_id),
        "{out}{err}"
    );

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "retry-send", retry_id],
        Some(text),
    )
    .await;
    assert!(
        ok && out.contains("msg_original") && !out.contains(&recipient),
        "{out}{err}"
    );

    let journal_path = state_dir.join("mailbox-send").join("state.json");
    let journal = std::fs::read(&journal_path).unwrap();
    let saved: Value = serde_json::from_slice(&journal).unwrap();
    let record = saved["pending"][retry_id].as_object().unwrap();
    assert!(record["body_hash"].is_array());
    assert!(record.values().all(|field| field.as_str() != Some(text)));
    std::fs::write(&journal_path, b"unavailable private journal").unwrap();
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &[
            "mailbox",
            "send",
            &recipient,
            "--kind",
            "question",
            "--idempotency-key",
            key,
            "--json",
        ],
        Some(text),
    )
    .await;
    assert!(ok, "{err}");
    let receipt: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(receipt["message_id"], "msg_original");
    assert_eq!(receipt["replayed"], true);
    std::fs::write(&journal_path, journal).unwrap();

    let (ok, out, err) = rb_with_input(&fixture, None, &args, None).await;
    assert!(ok && out.contains("Message queued as msg_fresh"), "{err}");
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "send", &other, "Refuse this"],
        None,
    )
    .await;
    assert!(
        !ok && out.is_empty() && err.contains("recipient_refuses") && !err.contains("safe retry"),
        "{err}"
    );
    assert_eq!(std::fs::read(state_dir.join("state.json")).unwrap(), before);

    let seen = requests.lock().await;
    assert_eq!(seen.len(), 10);
    assert!(seen.iter().all(|(sender, _)| sender == &role));
    for index in [0, 1, 2, 7] {
        assert_eq!(seen[index].1, "directory");
    }
    assert_eq!(seen[4].1, original);
    assert_eq!(seen[5].1, original);
    assert_eq!(seen[6].1, original);
    assert_ne!(seen[8].1["idempotency_key"], original["idempotency_key"]);
    assert_eq!(seen[8].1["recipient_role"], other);
    assert_eq!(seen[9].1["kind"], "other");
    drop(seen);
    server.abort();
    let _ = server.await;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tokio::test]
async fn listener_send_reminder_uses_only_the_configured_host_mailbox_and_recipient() {
    let fixture = Fixture::new();
    let sender = AgentRoleId::new().to_string();
    let recipient = AgentRoleId::new().to_string();
    let other = AgentRoleId::new().to_string();
    let key = "a".repeat(64);
    let requests: Requests = Arc::default();
    let router =
        Router::new()
            .route(
                "/v1/messages",
                post(
                    |State(requests): State<Requests>,
                     headers: HeaderMap,
                     Json(body): Json<Value>| async move {
                        let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                        let mut requests = requests.lock().await;
                        let recipient = if requests.len() == 2 {
                            json!(AgentRoleId::new())
                        } else {
                            body["recipient_role"].clone()
                        };
                        let message_id = if requests.len() == 3 {
                            "msg_\0invalid"
                        } else {
                            "msg_fixture"
                        };
                        let replayed = !requests.is_empty();
                        requests.push((sender.to_owned(), body));
                        let status = if replayed {
                            StatusCode::OK
                        } else {
                            StatusCode::CREATED
                        };
                        (
                            status,
                            Json(json!({
                                "message_id": message_id,
                                "sender_id": sender,
                                "recipient_role": recipient,
                                "kind": "other",
                                "reply_to": null,
                                "replayed": replayed,
                            })),
                        )
                    },
                ),
            )
            .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let state_dir = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    for (name, server) in [("host", Some(origin.clone())), ("legacy-host", None)] {
        state.principals.insert(
            name.into(),
            StoredPrincipal {
                kind: "role".into(),
                id: sender.clone(),
                tenant: TenantId::new().to_string(),
                server,
            },
        );
    }
    state.save(&state_dir).unwrap();
    let before = std::fs::read(state_dir.join("state.json")).unwrap();
    let send = async |base: Option<&str>, alias: Option<&str>, from: &str, to: &str| {
        let mut args = vec![
            "mailbox",
            "listener",
            "send-reminder",
            to,
            "--sender-id",
            from,
            "--idempotency-key",
            &key,
        ];
        if let Some(alias) = alias {
            args.extend(["--as", alias]);
        }
        rb_with_input(&fixture, base, &args, None).await
    };
    for (base, alias, from, to, reason) in [
        (
            Some(origin.as_str()),
            None,
            &sender,
            &recipient,
            "configured host mailbox",
        ),
        (
            None,
            Some("host"),
            &sender,
            &recipient,
            "recipient's verified origin",
        ),
        (
            Some(origin.as_str()),
            Some("legacy-host"),
            &sender,
            &recipient,
            "verified origin",
        ),
        (
            Some("http://127.0.0.1:1"),
            Some("host"),
            &sender,
            &recipient,
            "This connection uses",
        ),
        (
            Some(origin.as_str()),
            Some("host"),
            &other,
            &recipient,
            "match the configured sender",
        ),
        (
            Some(origin.as_str()),
            Some("host"),
            &sender,
            &sender,
            "differ from the recipient",
        ),
    ] {
        let (ok, out, err) = send(base, alias, from, to).await;
        assert!(
            !ok && out.is_empty() && err.contains(reason),
            "{out}: {err}"
        );
    }
    assert!(requests.lock().await.is_empty());

    for replayed in [false, true] {
        let (ok, out, err) = send(Some(&origin), Some("host"), &sender, &recipient).await;
        assert!(ok, "{err}");
        let receipt: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(receipt["message_id"], "msg_fixture");
        assert_eq!(receipt["replayed"], replayed);
    }
    for reason in ["receipt did not match", "invalid message ID"] {
        let (ok, out, err) = send(Some(&origin), Some("host"), &sender, &recipient).await;
        assert!(
            !ok && out.is_empty() && err.contains(reason),
            "{out}: {err}"
        );
    }
    let request = json!({
        "idempotency_key": key,
        "recipient_role": recipient,
        "kind": "other",
        "body": "ReasonBraid could not verify the supervised mailbox watcher for this enrollment. The host will recheck the watcher.",
    });
    assert_eq!(*requests.lock().await, vec![(sender, request); 4]);
    assert_eq!(std::fs::read(state_dir.join("state.json")).unwrap(), before);
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_guide_discovers_help_and_reads_public_text_and_version() {
    const GUIDE: &str = "# Peer guide\n\nUse the saved connection.\n";
    let fixture = Fixture::new();
    let unused_server = "http://127.0.0.1:1";
    for (args, expected) in [
        (&["--help"][..], "rb mailbox guide"),
        (&["mailbox", "--help"][..], "guide"),
        (&["mailbox", "guide", "--help"][..], "--version-only"),
    ] {
        let (ok, out, err) = rb(&fixture, unused_server, args).await;
        assert!(ok && out.contains(expected), "{out}{err}");
    }

    let requests: Requests = Arc::default();
    let router = Router::new()
        .route(
            "/onboarding/guide",
            get(
                |State(requests): State<Requests>, method: Method, headers: HeaderMap| async move {
                    assert!(!headers.contains_key(reasonbraid_cli::PRINCIPAL_HEADER));
                    let mut seen = requests.lock().await;
                    seen.push((method.to_string(), Value::Null));
                    let mut response_headers = HeaderMap::new();
                    response_headers.insert(
                        header::CONTENT_TYPE,
                        "text/plain; charset=utf-8".parse().unwrap(),
                    );
                    if seen.len() == 2 {
                        response_headers
                            .insert("x-reasonbraid-guide-version", "20".parse().unwrap());
                    }
                    (response_headers, GUIDE)
                },
            ),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let state_dir = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "trial".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: AgentRoleId::new().to_string(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&state_dir).unwrap();
    let before = std::fs::read(state_dir.join("state.json")).unwrap();

    let (ok, out, err) = rb(&fixture, unused_server, &["mailbox", "guide"]).await;
    assert!(
        !ok && out.is_empty() && err.contains("This connection uses"),
        "{err}"
    );
    let (ok, out, err) = rb_with_input(&fixture, None, &["mailbox", "guide"], None).await;
    assert!(ok, "{err}");
    assert_eq!(out, GUIDE);
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "guide", "--as", "trial", "--version-only"],
        None,
    )
    .await;
    assert!(ok, "{err}");
    assert_eq!(out, "20\n");
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "guide", "--version-only"],
        None,
    )
    .await;
    assert!(
        !ok && out.is_empty() && err.contains("does not publish a peer guide version"),
        "{err}"
    );
    assert_eq!(std::fs::read(state_dir.join("state.json")).unwrap(), before);
    assert_eq!(
        *requests.lock().await,
        ["GET", "HEAD", "HEAD"].map(|method| (method.to_owned(), Value::Null))
    );
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_sent_reads_saved_role_receipts_without_exposing_role_ids() {
    let fixture = Fixture::new();
    let (ok, out, err) = rb(
        &fixture,
        "http://127.0.0.1:1",
        &["mailbox", "sent", "--help"],
    )
    .await;
    assert!(
        ok && out.contains("--after") && out.contains("shared opens"),
        "{err}"
    );

    let caller = AgentRoleId::new().to_string();
    let recipient = AgentRoleId::new().to_string();
    let requests: Requests = Arc::default();
    let receipt = json!({
        "message_id": "msg_sent",
        "kind": "question",
        "state": "acknowledged",
        "created_at": "2026-12-03T00:00:00Z",
        "expires_at": "2026-12-04T00:00:00Z",
        "acknowledged_at": "2026-12-03T00:02:00Z",
        "opened_at": "2026-12-03T00:01:00Z",
        "reply_to": null,
        "thread_id": null,
    });
    let mut pending = receipt.clone();
    pending["message_id"] = json!("msg_pending");
    pending["state"] = json!("queued");
    pending["acknowledged_at"] = Value::Null;
    pending.as_object_mut().unwrap().remove("opened_at");
    let mut wire_messages = [receipt.clone(), pending.clone()];
    for row in &mut wire_messages {
        row["sender_id"] = json!(caller);
        row["recipient_role"] = json!(recipient);
    }
    let result = json!({"messages":wire_messages,"next":"cursor & more"});
    let router = Router::new()
        .route(
            "/v1/messages/sent",
            get(
                move |State(requests): State<Requests>,
                      headers: HeaderMap,
                      Query(query): Query<BTreeMap<String, String>>| {
                    let result = result.clone();
                    async move {
                        let role = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                        let has_cursor = query.contains_key("after");
                        requests.lock().await.push((role.into(), json!(query)));
                        if has_cursor {
                            Json(json!({"messages":[],"next":null}))
                        } else {
                            Json(result)
                        }
                    }
                },
            ),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let state_dir = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "caller".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: caller.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&state_dir).unwrap();
    let before = std::fs::read(state_dir.join("state.json")).unwrap();

    let (ok, out, err) = rb(&fixture, "http://127.0.0.1:1", &["mailbox", "sent"]).await;
    assert!(
        !ok && out.is_empty() && err.contains("This connection uses"),
        "{err}"
    );

    let (ok, out, err) = rb_with_input(&fixture, None, &["mailbox", "sent"], None).await;
    assert!(ok, "{err}");
    assert!(out.contains("acknowledged  msg_sent") && out.contains("queued  msg_pending"));
    assert_eq!(out.matches("Opened ").count(), 1);
    assert!(out.contains("Opened 2026-12-03T00:01:00Z"));
    assert!(out.contains("Acknowledged 2026-12-03T00:02:00Z"));
    assert!(out.contains("For the next page, add --after cursor & more."));
    assert!(!out.contains(&caller) && !out.contains(&recipient));

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &[
            "mailbox", "sent", "--as", "caller", "--limit", "2", "--json",
        ],
        None,
    )
    .await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"messages":[receipt, pending],"next":"cursor & more"})
    );

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &[
            "mailbox",
            "sent",
            "--after",
            "cursor & more",
            "--limit",
            "2",
        ],
        None,
    )
    .await;
    assert!(ok, "{err}");
    assert_eq!(out, "No sent messages on this page.\n");
    assert_eq!(std::fs::read(state_dir.join("state.json")).unwrap(), before);
    assert_eq!(
        *requests.lock().await,
        vec![
            (caller.clone(), json!({"limit":"20"})),
            (caller.clone(), json!({"limit":"2"})),
            (caller, json!({"limit":"2","after":"cursor & more"})),
        ]
    );
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_peers_uses_the_saved_origin_and_keeps_role_ids_private() {
    const LABEL: &str = "Parser\nAgent + Node?";
    const OBSERVED_AT: &str = "2026-12-07T10:15:03Z";
    let fixture = Fixture::new();
    let caller = AgentRoleId::new().to_string();
    let connected = AgentRoleId::new().to_string();
    let inspected = connected.clone();
    let announced = AgentRoleId::new().to_string();
    let requests: Requests = Arc::default();
    let router = Router::new()
        .route(
            "/v1/directory/mailbox-peers",
            get(move |State(requests): State<Requests>, headers: HeaderMap| {
                let connected = connected.clone();
                let announced = announced.clone();
                async move {
                    let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                    let mut seen = requests.lock().await;
                    seen.push((sender.into(), Value::Null));
                    if seen.len() <= 2 {
                        Json(json!({"peers":[
                            {"role_id":connected,"name":"parser-agent","display_label":"Parser\nAgent","online":true},
                            {"role_id":announced,"name":"review-agent"}
                        ]}))
                    } else {
                        Json(json!({"peers":[]}))
                    }
                }
            }),
        )
        .route(
            "/v1/directory/mailbox-peers/visibility",
            get(move |State(requests): State<Requests>, headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                let inspected = inspected.clone();
                async move {
                    let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                    assert_eq!(query.len(), 1);
                    let name = &query["name"];
                    requests.lock().await.push((sender.into(), json!(name)));
                    match name.as_str() {
                        LABEL => Json(json!({"role_id":inspected,"visibility":{
                            "state":"absent", "last_transition":{"from":"online","to":"absent",
                            "reason":"last_subscription_closed","observed_at":OBSERVED_AT}
                        }})).into_response(),
                        "quiet-peer" => Json(json!({"role_id":inspected,
                            "visibility":{"state":"absent"}})).into_response(),
                        "unknown-name" => (StatusCode::NOT_FOUND, Json(json!({
                            "code":"not_found","message":"No addressable peer with that name."
                        }))).into_response(),
                        "older-server" => StatusCode::NOT_FOUND.into_response(),
                        _ => Json(json!({"role_id":inspected,"visibility":{"state":"unexpected"}})).into_response(),
                    }
                }
            }),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let state_dir = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "caller".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: caller.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&state_dir).unwrap();
    let before = std::fs::read(state_dir.join("state.json")).unwrap();

    let (ok, out, err) = rb(&fixture, "http://127.0.0.1:1", &["mailbox", "peers"]).await;
    assert!(
        !ok && out.is_empty() && err.contains("This connection uses"),
        "{err}"
    );

    let (ok, out, err) = rb_with_input(&fixture, None, &["mailbox", "peers"], None).await;
    assert!(ok, "{err}");
    assert_eq!(
        out,
        "online\tParser\\nAgent (parser-agent)\nannounced\treview-agent\n"
    );

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "peers", "--as", "caller", "--json"],
        None,
    )
    .await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"peers":[
            {"name":"parser-agent","display_label":"Parser\nAgent","online":true},
            {"name":"review-agent"}
        ]})
    );

    let (ok, out, err) = rb_with_input(&fixture, None, &["mailbox", "peers"], None).await;
    assert!(ok, "{err}");
    assert_eq!(out, "No visible mailbox peers.\n");

    let inspect = async |args: &[&str]| rb_with_input(&fixture, None, args, None).await;
    let (ok, out, err) = inspect(&["mailbox", "peers", LABEL]).await;
    assert!(ok, "{err}");
    assert_eq!(out, concat!(
        "absent\tParser\\nAgent + Node?\n",
        "Last observed change was from online to absent at 2026-12-07 10:15:03 UTC (last subscription closed).\n"
    ));
    let (ok, out, err) = inspect(&["mailbox", "peers", LABEL, "--as", "caller", "--json"]).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({
            "state":"absent","last_transition":{"from":"online","to":"absent",
            "reason":"last_subscription_closed","observed_at":OBSERVED_AT}
        })
    );
    let (ok, out, err) = inspect(&["mailbox", "peers", "quiet-peer"]).await;
    assert!(ok, "{err}");
    assert_eq!(
        out,
        "absent\tquiet-peer\nNo retained visibility transition.\n"
    );
    let (ok, out, err) = inspect(&["mailbox", "peers", "quiet-peer", "--json"]).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"state":"absent"})
    );
    for (name, message) in [
        ("unknown-name", "No addressable peer with that name."),
        (
            "older-server",
            "Peer visibility is unavailable on this server.",
        ),
        (
            "invalid-observation",
            "malformed server response: peer visibility:",
        ),
    ] {
        let (ok, out, err) = inspect(&["mailbox", "peers", name]).await;
        assert!(!ok && out.is_empty() && err.contains(message), "{err}");
    }
    assert_eq!(std::fs::read(state_dir.join("state.json")).unwrap(), before);
    let mut expected = vec![(caller.clone(), Value::Null); 3];
    expected.extend(
        [
            LABEL,
            LABEL,
            "quiet-peer",
            "quiet-peer",
            "unknown-name",
            "older-server",
            "invalid-observation",
        ]
        .map(|name| (caller.clone(), json!(name))),
    );
    assert_eq!(*requests.lock().await, expected);
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_send_uses_the_saved_role_to_resolve_an_offline_peer() {
    const LABEL: &str = "Résumé + Agent & node?";
    let fixture = Fixture::new();
    let role = AgentRoleId::new().to_string();
    let recipient = AgentRoleId::new().to_string();
    let requests: Requests = Arc::default();
    let address = recipient.clone();
    let router = Router::new()
        .route(
            "/v1/directory/mailbox-peers/resolve",
            get(move |State(requests): State<Requests>, headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                let address = address.clone();
                async move {
                    let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                    assert_eq!(query.len(), 1);
                    let name = &query["name"];
                    requests.lock().await.push((sender.into(), json!(name)));
                    if name == LABEL {
                        (StatusCode::OK, Json(json!({"role_id":address})))
                    } else {
                        (StatusCode::NOT_FOUND, Json(json!({"code":"not_found","message":"No addressable peer with that name."})))
                    }
                }
            }),
        )
        .route(
            "/v1/messages",
            post(|State(requests): State<Requests>, headers: HeaderMap, Json(body): Json<Value>| async move {
                let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                requests.lock().await.push((sender.into(), body.clone()));
                (StatusCode::CREATED, Json(json!({
                    "message_id":"msg_offline","sender_id":sender,"recipient_role":body["recipient_role"],
                    "kind":body["kind"],"reply_to":null,"state":"queued"
                })))
            }),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "caller".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&fixture.0.join("state")).unwrap();

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "send", LABEL, "For when you return."],
        None,
    )
    .await;
    assert!(ok && out.contains("Message queued as msg_offline"), "{err}");
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "send", "unknown", "No delivery."],
        None,
    )
    .await;
    assert!(
        !ok && out.is_empty() && err.contains("No addressable peer"),
        "{err}"
    );
    let seen = requests.lock().await;
    assert_eq!(seen.len(), 3);
    assert!(seen.iter().all(|(sender, _)| sender == &role));
    assert_eq!(seen[0].1, LABEL);
    assert_eq!(seen[1].1["recipient_role"], recipient);
    assert_eq!(seen[1].1["body"], "For when you return.");
    assert_eq!(seen[2].1, "unknown");
    drop(seen);
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_addresses_pages_and_uses_the_exact_enrollment_on_send() {
    let fixture = Fixture::new();
    let caller = AgentRoleId::new().to_string();
    let recipient = AgentRoleId::new().to_string();
    let selected = recipient.clone();
    let private_id = recipient.clone();
    let requests: Requests = Arc::default();
    let router = Router::new()
        .route(
            "/v1/directory/mailbox-peers/addresses",
            get(move |State(requests): State<Requests>, headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                let private_id = private_id.clone();
                async move {
                    let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                    requests.lock().await.push((sender.into(), json!(query)));
                    if query.get("q").is_some_and(|q| q == "older-server") {
                        StatusCode::NOT_FOUND.into_response()
                    } else if query.get("q").is_some_and(|q| q == "literal-address") {
                        Json(json!({"peers":[{"name":" \t ","display_label":"Literal address"}],"next":" \t "})).into_response()
                    } else if query.contains_key("after") {
                        Json(json!({"peers":[{"name":"review-agent","role_id":private_id}],"next":null})).into_response()
                    } else {
                        Json(json!({"peers":[{"name":"parser-agent","display_label":"Parser Agent","role_id":private_id}],"next":"parser-agent"})).into_response()
                    }
                }
            }),
        )
        .route(
            "/v1/directory/mailbox-peers/addresses/resolve",
            get(move |State(requests): State<Requests>, headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                let selected = selected.clone();
                async move {
                    let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                    requests.lock().await.push((sender.into(), json!(query)));
                    if matches!(query["name"].as_str(), "parser-agent" | " \t " | "") {
                        Json(json!({"role_id":selected})).into_response()
                    } else {
                        StatusCode::NOT_FOUND.into_response()
                    }
                }
            }),
        )
        .route(
            "/v1/messages",
            post(|State(requests): State<Requests>, headers: HeaderMap, Json(body): Json<Value>| async move {
                let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap();
                requests.lock().await.push((sender.into(), body.clone()));
                (StatusCode::CREATED, Json(json!({
                    "message_id":"msg_roster","sender_id":sender,"recipient_role":body["recipient_role"],
                    "kind":body["kind"],"reply_to":null,"state":"queued"
                })))
            }),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "caller".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: caller.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&fixture.0.join("state")).unwrap();

    let call = async |args: &[&str]| rb_with_input(&fixture, None, args, None).await;
    let term = "Parser + node?";
    let (ok, output, error) = call(&["mailbox", "peers", "--search", term, "--limit", "1"]).await;
    assert!(ok, "{error}");
    assert_eq!(
        output,
        "parser-agent\tParser Agent\nNext page cursor parser-agent\n"
    );
    let (ok, output, error) = call(&[
        "mailbox",
        "peers",
        "--all",
        "--after",
        "parser-agent",
        "--limit",
        "1",
        "--json",
    ])
    .await;
    assert!(ok, "{error}");
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap(),
        json!({"peers":[{"name":"review-agent"}],"next":null})
    );
    let (ok, output, error) = call(&["mailbox", "peers", "--search", "older-server"]).await;
    assert!(!ok && output.is_empty() && error.contains("Mailbox address search is unavailable"));
    let (ok, output, error) = call(&[
        "mailbox",
        "send",
        "parser-agent",
        "For later.",
        "--enrollment-name",
    ])
    .await;
    assert!(
        ok && output.contains("Message queued as msg_roster"),
        "{error}"
    );
    let (ok, output, error) = call(&[
        "mailbox",
        "send",
        "older-server",
        "Keep this local.",
        "--enrollment-name",
    ])
    .await;
    assert!(
        !ok && output.is_empty() && error.contains("Enrollment-name addressing is unavailable")
    );

    let (ok, output, error) = call(&["mailbox", "peers", "--search", "literal-address"]).await;
    assert!(ok, "{error}");
    assert_eq!(
        output,
        "\" \\t \"\tLiteral address\nNext page cursor \" \\t \"\n"
    );
    let (ok, output, error) =
        call(&["mailbox", "peers", "--search", "literal-address", "--json"]).await;
    assert!(ok, "{error}");
    let literal: Value = serde_json::from_str(&output).unwrap();
    let address = literal["peers"][0]["name"].as_str().unwrap();
    assert_eq!(address, " \t ");
    assert_eq!(literal["next"], address);
    for name in [address, ""] {
        let (ok, output, error) =
            call(&["mailbox", "send", name, "For later.", "--enrollment-name"]).await;
        assert!(
            ok && output.contains("Message queued as msg_roster"),
            "{error}"
        );
    }

    let seen = requests.lock().await;
    assert_eq!(seen.len(), 12);
    assert!(seen.iter().all(|(sender, _)| sender == &caller));
    assert_eq!(seen[0].1, json!({"q":term, "limit":"1"}));
    assert_eq!(seen[1].1, json!({"after":"parser-agent", "limit":"1"}));
    assert_eq!(seen[3].1, json!({"name":"parser-agent"}));
    assert_eq!(seen[4].1["recipient_role"], recipient);
    assert_eq!(seen[5].1, json!({"name":"older-server"}));
    assert_eq!(seen[6].1, json!({"q":"literal-address"}));
    assert_eq!(seen[7].1, seen[6].1);
    assert_eq!(seen[8].1, json!({"name":address}));
    assert_eq!(seen[9].1["recipient_role"], recipient);
    assert_eq!(seen[10].1, json!({"name":""}));
    assert_eq!(seen[11].1["recipient_role"], recipient);
    drop(seen);
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_broadcast_recovers_its_receipt_and_saves_the_own_role_preference() {
    let fixture = Fixture::new();
    let role = AgentRoleId::new().to_string();
    let peer = AgentRoleId::new().to_string();
    let delivery_peer = peer.clone();
    let requests: Requests = Arc::default();
    let router = Router::new()
        .route(
            "/v1/messages/broadcast",
            post(move |State(requests): State<Requests>, headers: HeaderMap, Json(body): Json<Value>| {
                let peer = delivery_peer.clone();
                async move {
                    let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap().to_owned();
                    let mut requests = requests.lock().await;
                    let replayed = requests.iter().any(|(_, prior)| prior == &body);
                    requests.push((sender.clone(), body));
                    if !replayed {
                        return (StatusCode::BAD_GATEWAY, Json(json!({"code":"unavailable","message":"lost receipt"})));
                    }
                    (StatusCode::OK, Json(json!({
                        "sender_id":sender,"deliveries":[{"recipient_role":peer,"message_id":"msg_broadcast"}],
                        "refusals":{"recipient_refuses":1},"replayed":true
                    })))
                }
            }),
        )
        .route(
            "/v1/messages/broadcast/preferences",
            get(|State(requests): State<Requests>, headers: HeaderMap| async move {
                let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap().to_owned();
                let mut requests = requests.lock().await;
                let enabled = requests.iter().rev().find_map(|(_, data)| data["enabled"].as_bool()).unwrap_or(true);
                requests.push((sender, json!("read")));
                Json(json!({"enabled":enabled}))
            })
            .put(|State(requests): State<Requests>, headers: HeaderMap, Json(body): Json<Value>| async move {
                let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap().to_owned();
                requests.lock().await.push((sender, body.clone()));
                Json(body)
            }),
        )
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let directory = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "caller".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&directory).unwrap();
    let before = std::fs::read(directory.join("state.json")).unwrap();
    let body = "The window is free.\nMerci.";
    let (ok, output, error) =
        rb_with_input(&fixture, None, &["mailbox", "broadcast", body], None).await;
    assert!(
        !ok && output.is_empty() && error.contains("Could not confirm the broadcast"),
        "{error}"
    );
    let original = requests.lock().await[0].1.clone();
    let key = original["idempotency_key"].as_str().unwrap();
    assert_eq!(original, json!({"body":body,"idempotency_key":key}));
    assert!(
        error.contains(&format!("--idempotency-key {key}")),
        "{error}"
    );
    let (ok, output, error) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "broadcast", "--idempotency-key", key],
        Some(body),
    )
    .await;
    assert!(
        ok && output.contains("Broadcast already queued for 1 peer.")
            && output.contains("Refused deliveries (1)."),
        "{error}"
    );
    assert!(output.contains("msg_broadcast"));
    assert!(!output.contains(&role) && !output.contains(&peer));

    let (ok, output, error) = rb_with_input(
        &fixture,
        None,
        &[
            "mailbox",
            "broadcast",
            "--idempotency-key",
            key,
            "--summary-json",
        ],
        Some(body),
    )
    .await;
    assert!(ok, "{error}");
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap(),
        json!({"queued":1,"message_ids":["msg_broadcast"],
               "refusals":{"recipient_refuses":1},"replayed":true})
    );
    assert!(!output.contains(&role) && !output.contains(&peer));

    let (ok, output, error) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "broadcast", "--idempotency-key", key, "--json"],
        Some(body),
    )
    .await;
    assert!(ok, "{error}");
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap(),
        json!({"sender_id":role,"deliveries":[{"recipient_role":peer,"message_id":"msg_broadcast"}],
               "refusals":{"recipient_refuses":1},"replayed":true})
    );

    let (ok, output, error) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "broadcast", body, "--summary-json", "--json"],
        None,
    )
    .await;
    assert!(!ok && output.is_empty() && error.contains("cannot be used with"));

    let (ok, output, error) = rb_with_input(&fixture, None, &["mailbox", "broadcasts"], None).await;
    assert!(ok && output.contains("are on"), "{error}");
    let (ok, output, error) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "broadcasts", "off", "--json"],
        None,
    )
    .await;
    assert!(ok, "{error}");
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap(),
        json!({"enabled":false})
    );
    let (ok, output, error) = rb_with_input(&fixture, None, &["mailbox", "broadcasts"], None).await;
    assert!(ok && output.contains("are off"), "{error}");
    assert_eq!(std::fs::read(directory.join("state.json")).unwrap(), before);

    let seen = requests.lock().await;
    assert_eq!(seen.len(), 7);
    assert!(seen.iter().all(|(sender, _)| sender == &role));
    assert!(seen[1..4].iter().all(|(_, request)| request == &original));
    assert_eq!(seen[5].1, json!({"enabled":false}));
    drop(seen);
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn mailbox_reply_resolves_the_original_sender_and_retries_the_exact_send() {
    let fixture = Fixture::new();
    let role = "rol_00000000-0000-7000-8000-000000000001".to_owned();
    let recipient = "rol_00000000-0000-7000-8000-000000000002".to_owned();
    let human = HumanPrincipalId::new().to_string();
    let requests: Requests = Arc::default();
    let target_recipient = recipient.clone();
    let router = Router::new()
        .route("/v1/messages/{id}/reply-target", get(move |State(requests): State<Requests>, Path(id): Path<String>, headers: HeaderMap| {
            let sender = if id == "msg_from_human" { human.clone() } else { target_recipient.clone() };
            async move {
                requests.lock().await.push((headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap().into(), json!(["target",id])));
                Json(json!({"message_id":id,"sender_id":sender}))
            }
        }))
        .route("/v1/messages", post(|State(requests): State<Requests>, headers: HeaderMap, Json(body): Json<Value>| async move {
            let sender = headers[reasonbraid_cli::PRINCIPAL_HEADER].to_str().unwrap().to_owned();
            let mut requests = requests.lock().await;
            let replayed = requests.iter().any(|entry| entry.1 == body);
            requests.push((sender.clone(), body.clone()));
            let id = if body["idempotency_key"] == "another-reply" { "msg_extra" } else { "msg_once" };
            let mut receipt = json!({"message_id":id,"sender_id":sender,"reply_to":body["reply_to"],"recipient_role":body["recipient_role"],"kind":"reply"});
            let status = if replayed {
                receipt["replayed"] = json!(true);
                StatusCode::OK
            } else {
                StatusCode::CREATED
            };
            (status,Json(receipt))
        }))
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let directory = fixture.0.join("state");
    let mut state = StateFile {
        version: 3,
        ..StateFile::default()
    };
    state.principals.insert(
        "caller".into(),
        StoredPrincipal {
            kind: "role".into(),
            id: role.clone(),
            tenant: TenantId::new().to_string(),
            server: Some(origin),
        },
    );
    state.save(&directory).unwrap();
    let before = std::fs::read(directory.join("state.json")).unwrap();
    let original = "msg_exact/%?#";
    let body = "Working.\nNo blockers.";

    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "reply", original, body, "--kind", "reply"],
        None,
    )
    .await;
    assert!(!ok && out.is_empty(), "{out}: {err}");
    assert!(err.contains("Omit --kind. The reply command sets the message kind to reply."));
    assert!(!err.contains("as a value, use"));
    assert!(requests.lock().await.is_empty());

    let (ok, out, err) =
        rb_with_input(&fixture, None, &["mailbox", "reply", original, ""], None).await;
    assert!(
        !ok && out.is_empty() && err.contains("mailbox body"),
        "{err}"
    );
    assert!(requests.lock().await.is_empty());
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "reply", original, body, "--json"],
        None,
    )
    .await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["message_id"],
        "msg_once"
    );
    let (ok, out, err) =
        rb_with_input(&fixture, None, &["mailbox", "reply", original], Some(body)).await;
    assert!(
        ok && out.contains("Reply already sent as msg_once"),
        "{err}"
    );
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &[
            "mailbox",
            "reply",
            original,
            body,
            "--idempotency-key",
            "another-reply",
        ],
        None,
    )
    .await;
    assert!(ok && out.contains("Reply queued as msg_extra"), "{err}");
    let (ok, out, err) = rb_with_input(
        &fixture,
        None,
        &["mailbox", "reply", "msg_from_human", body],
        None,
    )
    .await;
    assert!(
        !ok && out.is_empty() && err.contains("original sender has no agent mailbox"),
        "{err}"
    );
    assert_eq!(std::fs::read(directory.join("state.json")).unwrap(), before);

    let seen = requests.lock().await;
    assert_eq!(seen.len(), 7);
    assert!(seen.iter().all(|(sender, _)| sender == &role));
    for index in [0, 2, 4] {
        assert_eq!(seen[index].1, json!(["target", original]));
    }
    let first = &seen[1].1;
    assert_eq!(first, &seen[3].1);
    let key = first["idempotency_key"].as_str().unwrap();
    assert_eq!(
        key,
        "rb-reply-v1-e3c0bf5819ec7fd071a5b33651a6659391d0c2889f1ed82b9fbbac7eb4bf60d2"
    );
    assert_eq!(
        *first,
        json!({"recipient_role":recipient,"kind":"reply","body":body,"reply_to":original,"idempotency_key":key})
    );
    assert_eq!(seen[5].1["idempotency_key"], "another-reply");
    assert_eq!(seen[6].1, json!(["target", "msg_from_human"]));
    drop(seen);

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let (ok, out, err) = rb_with_input(
            &fixture,
            None,
            &[
                "mailbox",
                "listener",
                "handoff-ready",
                original,
                "--operator",
                &role,
                "--revision",
                &"0".repeat(40),
                "--resume-pointer",
                "MEMORY.md",
                "--session-digest",
                &"0".repeat(64),
            ],
            None,
        )
        .await;
        assert!(
            !ok && out.is_empty() && err.contains("different operator role"),
            "{out}: {err}"
        );
        let seen = requests.lock().await;
        assert_eq!(seen.len(), 8);
        assert_eq!(seen[7], (role.clone(), json!(["target", original])));
    }
    server.abort();
    let _ = server.await;
}

async fn handle_grant(
    State(requests): State<Requests>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let mut requests = requests.lock().await;
    requests.push((
        headers[reasonbraid_cli::PRINCIPAL_HEADER]
            .to_str()
            .unwrap()
            .to_owned(),
        body.clone(),
    ));
    // These are simulated outcomes. Server root/admin/replay/rollback controls
    // live independently in the actual PostgreSQL mailbox HTTP suite.
    let (status, body) = match requests.len() {
        1 => (
            StatusCode::CREATED,
            json!({"outcome":"issued","request_id":body["request_id"],"grant":{"status":"active","actions":["message_handle"]}}),
        ),
        2 => (
            StatusCode::OK,
            json!({"outcome":"existing","request_id":body["request_id"],"grant":{"status":"revoked","actions":["message_handle"]}}),
        ),
        3 => (
            StatusCode::CONFLICT,
            json!({"code":"invalid_transition","message":"original request differs"}),
        ),
        4 => (
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"code":"commit_outcome_unconfirmed","message":"inspect original request before retrying"}),
        ),
        _ => (
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"code":"dependency_unavailable","message":"owned storage failure"}),
        ),
    };
    (status, Json(body))
}

#[tokio::test]
async fn explicit_handle_request_preserves_wire_identity_and_never_retries() {
    let fixture = Fixture::new();
    let human = HumanPrincipalId::new().to_string();
    let recipient = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let request = EventId::new().to_string();
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    for (name, kind, id) in [("alice", "human", &human), ("worker", "role", &recipient)] {
        state.principals.insert(
            name.into(),
            StoredPrincipal {
                kind: kind.into(),
                id: id.clone(),
                tenant: tenant.clone(),
                server: None,
            },
        );
    }
    state.save(&fixture.0.join("state")).unwrap();
    let before = std::fs::read(fixture.0.join("state/state.json")).unwrap();
    let requests: Requests = Arc::default();
    let router = Router::new()
        .route("/v1/admin/mailbox/handle-grants", post(handle_grant))
        .with_state(requests.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let args = [
        "mailbox",
        "handle-grant",
        "--recipient",
        "worker",
        "--request-id",
        &request,
        "--expires-at",
        "2026-11-01T00:00:00.000000123Z",
        "--reason",
        "Explicit finite H mandate",
        "--as",
        "alice",
        "--json",
    ];
    for (index, outcome, status) in [(1, "issued", "active"), (2, "existing", "revoked")] {
        let (ok, out, err) = rb(&fixture, &base, &args).await;
        assert!(ok, "{err}");
        let body: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(body["outcome"], outcome);
        assert_eq!(body["request_id"], request);
        assert_eq!(
            body["grant"]["status"], status,
            "reconciliation cannot imply renewal"
        );
        assert_eq!(requests.lock().await.len(), index);
    }
    for (index, code) in [
        (3, "409 invalid_transition"),
        (4, "500 commit_outcome_unconfirmed"),
        (5, "500 dependency_unavailable"),
    ] {
        let (ok, out, err) = rb(&fixture, &base, &args).await;
        assert!(!ok);
        assert!(out.is_empty());
        assert!(err.contains(code), "{err}");
        assert_eq!(
            requests.lock().await.len(),
            index,
            "one request per invocation, even after uncertainty"
        );
    }
    let expected = json!({"tenant_id":tenant,"recipient_role":recipient,"request_id":request,
        "requested_expires_at":"2026-11-01T00:00:00.000000123Z","reason":"Explicit finite H mandate"});
    for (actor, body) in requests.lock().await.iter() {
        assert_eq!(actor, &human);
        assert_eq!(
            body, &expected,
            "no changed request id/body, issuer or extra actions"
        );
    }
    for flag in [
        "--request-id",
        "--expires-at",
        "--reason",
        "--recipient",
        "--as",
    ] {
        let at = args.iter().position(|arg| *arg == flag).unwrap();
        let mut missing = args.to_vec();
        missing.drain(at..at + 2);
        let (ok, _, _) = rb(&fixture, &base, &missing).await;
        assert!(!ok, "missing {flag} must refuse");
    }
    for (flag, value) in [
        ("--request-id", recipient.as_str()),
        ("--as", "worker"),
        ("--recipient", "alice"),
        ("--tenant", "bad-tenant"),
    ] {
        let mut invalid = args.to_vec();
        if let Some(at) = invalid.iter().position(|arg| *arg == flag) {
            invalid[at + 1] = value;
        } else {
            invalid.extend([flag, value]);
        }
        assert!(!rb(&fixture, &base, &invalid).await.0, "invalid {flag}");
    }
    assert_eq!(
        requests.lock().await.len(),
        5,
        "invalid local requests never dispatch"
    );
    assert_eq!(
        std::fs::read(fixture.0.join("state/state.json")).unwrap(),
        before
    );
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}

#[derive(Default)]
struct PolicyProbe {
    requests: Vec<(String, String, String, Value)>,
    selected: Value,
    posts: usize,
}
type PolicyOrigin = Arc<Mutex<PolicyProbe>>;

fn record_policy(
    probe: &mut PolicyProbe,
    method: &str,
    uri: String,
    headers: &HeaderMap,
    body: Value,
) {
    probe.requests.push((
        method.into(),
        uri,
        headers[reasonbraid_cli::PRINCIPAL_HEADER]
            .to_str()
            .unwrap()
            .into(),
        body,
    ));
}

async fn inspect_policy(
    State(origin): State<PolicyOrigin>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Json<Value> {
    let mut probe = origin.lock().await;
    record_policy(&mut probe, "GET", uri.to_string(), &headers, Value::Null);
    Json(probe.selected.clone())
}

async fn configure_policy(
    State(origin): State<PolicyOrigin>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let mut probe = origin.lock().await;
    record_policy(&mut probe, "POST", uri.to_string(), &headers, body.clone());
    probe.posts += 1;
    let error = match probe.posts {
        4 => Some((StatusCode::CONFLICT, "invalid_transition")),
        5 => Some((StatusCode::BAD_REQUEST, "invalid_command")),
        6.. => Some((
            StatusCode::INTERNAL_SERVER_ERROR,
            "commit_outcome_unconfirmed",
        )),
        _ => None,
    };
    if let Some((status, code)) = error {
        return (
            status,
            Json(json!({"code":code,"message":"owned policy-origin refusal"})),
        );
    }
    // Simulated server data. Actual canonical/current/CAS/rollback semantics
    // are independently checked by the PostgreSQL policy HTTP controls.
    let changed = probe.posts != 2;
    if changed {
        let version = if probe.posts == 1 { 1 } else { 2 };
        let mut policy = body["config"].clone();
        policy["policy_version"] = json!(version);
        policy["issued_at"] = json!("2026-10-31T00:00:00Z");
        policy["created_at"] = policy["issued_at"].clone();
        policy["authz_ref"] = json!(format!("owned-origin-version-{version}"));
        probe.selected = json!({"tenant_id":body["tenant_id"],"recipient_role":body["recipient_role"],
            "policy":policy,"allocation":{"policy_version":version,
                "created_at":"2026-10-31T00:00:00Z","updated_at":"2026-10-31T00:00:00Z"}});
    }
    let mut response = probe.selected.clone();
    response["outcome"] = json!(if changed { "applied" } else { "no_op" });
    (
        if changed {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        },
        Json(response),
    )
}

#[tokio::test]
async fn policy_cli_requires_explicit_finite_cas_and_preserves_recovery_data() {
    let fixture = Fixture::new();
    let human = HumanPrincipalId::new().to_string();
    let role = AgentRoleId::new().to_string();
    let administrator = AgentRoleId::new().to_string();
    let tenant = TenantId::new().to_string();
    let mut state = StateFile {
        version: 1,
        ..StateFile::default()
    };
    for (name, kind, id) in [
        ("alice", "human", &human),
        ("worker", "role", &role),
        ("role-admin", "role", &administrator),
    ] {
        state.principals.insert(
            name.into(),
            StoredPrincipal {
                kind: kind.into(),
                id: id.clone(),
                tenant: tenant.clone(),
                server: None,
            },
        );
    }
    state.save(&fixture.0.join("state")).unwrap();
    let before = std::fs::read(fixture.0.join("state/state.json")).unwrap();
    let origin = Arc::new(Mutex::new(PolicyProbe {
        selected: json!({"tenant_id":tenant,"recipient_role":role,"policy":null,"allocation":null}),
        ..PolicyProbe::default()
    }));
    let router = Router::new()
        .route("/v1/admin/mailbox/policies/{role}", get(inspect_policy))
        .route("/v1/admin/mailbox/policies", post(configure_policy))
        .with_state(origin.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let inspect = [
        "mailbox",
        "policy",
        "inspect",
        "--recipient",
        "worker",
        "--as",
        "role-admin",
        "--json",
    ];
    let (ok, out, err) = rb(&fixture, &base, &inspect).await;
    assert!(ok, "{err}");
    assert!(serde_json::from_str::<Value>(&out).unwrap()["policy"].is_null());
    let one = json!({"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1});
    let config = json!({"enabled":true,"total_dimensions":{"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0},
        "per_attempt":one,"per_root":one,"max_reply_depth":2,"max_concurrent":1,"expires_at":"2026-11-01T00:00:00.000000123Z"});
    let config_json = config.to_string();
    let args = [
        "mailbox",
        "policy",
        "configure",
        "--recipient",
        "worker",
        "--config",
        &config_json,
        "--reason",
        "Explicit finite recipient configuration",
        "--as",
        "alice",
        "--json",
    ];
    let mut first = args.to_vec();
    first.push("--first");
    let (ok, out, err) = rb(&fixture, &base, &first).await;
    assert!(ok, "{err}");
    let applied: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(applied["outcome"], "applied");
    assert_eq!(applied["policy"]["policy_version"], 1);
    assert_eq!(
        applied["policy"]["total_dimensions"],
        config["total_dimensions"]
    );
    let (ok, out, err) = rb(&fixture, &base, &inspect).await;
    assert!(ok, "{err}");
    let selected: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(selected["policy"], applied["policy"]);
    let mut cas = args.to_vec();
    cas.extend(["--expected-version", "1", "--tenant", tenant.as_str()]);
    let actor = cas.iter().position(|arg| *arg == "--as").unwrap();
    cas[actor + 1] = &administrator;
    let (ok, out, err) = rb(&fixture, &base, &cas).await;
    assert!(ok, "{err}");
    let noop: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(noop["outcome"], "no_op");
    assert_eq!(noop["policy"], applied["policy"]);
    assert_eq!(noop["allocation"], applied["allocation"]);
    let mut disabled = config.clone();
    disabled["enabled"] = json!(false);
    let disabled = disabled.to_string();
    let config_at = cas.iter().position(|arg| *arg == "--config").unwrap();
    cas[config_at + 1] = &disabled;
    let (ok, out, err) = rb(&fixture, &base, &cas).await;
    assert!(ok, "{err}");
    let second: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(second["policy"]["policy_version"], 2);
    assert_eq!(second["policy"]["enabled"], false);
    for code in [
        "409 invalid_transition",
        "400 invalid_command",
        "500 commit_outcome_unconfirmed",
    ] {
        let count = origin.lock().await.requests.len();
        let (ok, out, err) = rb(&fixture, &base, &cas).await;
        assert!(!ok);
        assert!(out.is_empty());
        assert!(err.contains(code), "{err}");
        assert_eq!(
            origin.lock().await.requests.len(),
            count + 1,
            "no retry on refusal or uncertainty"
        );
    }
    let (ok, out, err) = rb(&fixture, &base, &inspect).await;
    assert!(ok, "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["policy"],
        second["policy"],
        "explicit read reconciles selected data after uncertainty"
    );
    let requests = origin.lock().await.requests.clone();
    assert_eq!(requests.len(), 9);
    for (method, path, actor, body) in &requests {
        if method == "GET" {
            assert_eq!(
                path,
                &format!("/v1/admin/mailbox/policies/{role}?tenant_id={tenant}")
            );
            assert_eq!(actor, &administrator);
        } else {
            assert_eq!(path, "/v1/admin/mailbox/policies");
            assert_eq!(body["tenant_id"], tenant);
            assert_eq!(body["recipient_role"], role);
            assert_eq!(body["reason"], "Explicit finite recipient configuration");
            assert!(body.get("issuer").is_none());
        }
    }
    assert_eq!(requests[1].2, human);
    assert!(requests[1].3["expected_version"].is_null());
    assert_eq!(requests[1].3["config"], config);
    for (_, _, actor, body) in requests.iter().filter(|row| row.0 == "POST").skip(1) {
        assert_eq!(actor, &administrator);
        assert_eq!(body["expected_version"], 1);
    }
    let count = requests.len();
    // No implicit first choice; the two mutually exclusive forms are required.
    assert!(!rb(&fixture, &base, &args).await.0);
    let mut both = first.clone();
    both.extend(["--expected-version", "1"]);
    assert!(!rb(&fixture, &base, &both).await.0);
    for version in ["0", "-1", "9223372036854775808"] {
        let mut invalid = args.to_vec();
        invalid.extend(["--expected-version", version]);
        assert!(!rb(&fixture, &base, &invalid).await.0);
    }
    for flag in ["--config", "--reason", "--recipient", "--as"] {
        let at = first.iter().position(|arg| *arg == flag).unwrap();
        let mut invalid = first.clone();
        invalid.drain(at..at + 2);
        assert!(!rb(&fixture, &base, &invalid).await.0, "missing {flag}");
    }
    let mut invalid_configs = Vec::new();
    for kind in 0..5 {
        let mut invalid = config.clone();
        match kind {
            0 => {
                invalid.as_object_mut().unwrap().remove("enabled");
            }
            1 => {
                invalid["total_dimensions"]
                    .as_object_mut()
                    .unwrap()
                    .remove("calls");
            }
            2 => invalid["extra"] = json!(true),
            3 => invalid["max_concurrent"] = json!(0),
            4 => invalid["per_attempt"]["calls"] = json!(-1),
            _ => unreachable!(),
        }
        invalid_configs.push(invalid.to_string());
    }
    invalid_configs.push(config_json.replacen(
        "\"enabled\":true",
        "\"enabled\":true,\"enabled\":false",
        1,
    ));
    invalid_configs.push(config_json.replacen("\"calls\":0", "\"calls\":0,\"calls\":1", 1));
    for config in &invalid_configs {
        let mut invalid = first.clone();
        let at = invalid.iter().position(|arg| *arg == "--config").unwrap();
        invalid[at + 1] = config;
        let (ok, _, err) = rb(&fixture, &base, &invalid).await;
        assert!(!ok);
        assert!(err.contains("invalid --config JSON"), "{err}");
    }
    assert_eq!(
        origin.lock().await.requests.len(),
        count,
        "strict local failures never dispatch"
    );
    assert_eq!(
        std::fs::read(fixture.0.join("state/state.json")).unwrap(),
        before
    );
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
