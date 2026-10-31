//! Real binary / owned HTTP-origin controls, not server authority qualification.

use axum::{extract::State, http::HeaderMap, http::StatusCode, routing::post, Json, Router};
use reasonbraid_cli::{StateFile, StoredPrincipal};
use reasonbraid_core::{AgentRoleId, EventId, HumanPrincipalId, TenantId};
use serde_json::{json, Value};
use std::{path::PathBuf, process::Stdio, sync::Arc, time::Duration};
use tokio::{io::AsyncReadExt, sync::Mutex};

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
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }
}

async fn rb(fixture: &Fixture, base: &str, args: &[&str]) -> (bool, String, String) {
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"))
        .args(args)
        .env("REASONBRAID_SERVER", base)
        .env("REASONBRAID_CLI_STATE", fixture.0.join("state"))
        .env("NO_PROXY", "127.0.0.1,localhost")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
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

type Requests = Arc<Mutex<Vec<(String, Value)>>>;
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
