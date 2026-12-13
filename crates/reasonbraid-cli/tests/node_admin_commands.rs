//! Operator CLI controls against an owned loopback origin.

use std::path::Path;
use std::process::Output;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::{HeaderMap, StatusCode};
use axum::{routing::post, Json, Router};
use reasonbraid_cli::{StateFile, StoredPrincipal};
use reasonbraid_core::fixture::Fixture;
use serde_json::{json, Value};

const ACTOR: &str = "hpr_00000000-0000-7000-8000-000000000001";
const TENANT: &str = "ten_00000000-0000-7000-8000-000000000002";
const NODE: &str = "nod_00000000-0000-7000-8000-000000000003";
const ATTEMPT: &str = "patt_00000000-0000-7000-8000-000000000004";
const SECOND_ATTEMPT: &str = "patt_00000000-0000-7000-8000-000000000005";
const ADJUDICATED_AT: &str = "2026-12-13T21:40:00.123456+00:00";

async fn adjudicate(
    base: &str,
    store: &Path,
    attempt: &str,
    verdict: &str,
    reason: &str,
    options: &[&str],
) -> Output {
    let mut cli = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
    cli.env("REASONBRAID_CLI_STATE", store)
        .kill_on_drop(true)
        .args([
            "--server",
            base,
            "node",
            "adjudicate",
            "--as",
            "operator",
            "--node",
            NODE,
            "--attempt",
            attempt,
            "--verdict",
            verdict,
            "--reason",
            reason,
        ])
        .args(options);
    tokio::time::timeout(Duration::from_secs(15), cli.output())
        .await
        .expect("the CLI returns within the test deadline")
        .expect("run the CLI")
}

#[tokio::test]
async fn adjudication_uses_the_saved_tenant_and_reports_the_exact_verdict() {
    let fixture = Fixture::create("operator-cli", "adjudication").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let store = fixture.join("state");
    let state = StateFile {
        version: 1,
        principals: [(
            "operator".into(),
            StoredPrincipal {
                kind: "human".into(),
                id: ACTOR.into(),
                tenant: TENANT.into(),
                server: None,
            },
        )]
        .into(),
        ..StateFile::default()
    };
    state.save(&store).unwrap();

    let requests = Arc::new(Mutex::new(Vec::new()));
    let captured = requests.clone();
    let app = Router::new().route(
        "/v1/admin/nodes/ambiguous-attempts/adjudicate",
        post(move |headers: HeaderMap, Json(body): Json<Value>| {
            let captured = captured.clone();
            async move {
                let principal = headers["x-reasonbraid-principal"]
                    .to_str()
                    .unwrap()
                    .to_owned();
                captured.lock().unwrap().push((principal, body.clone()));
                if body["reason"] == "repeat the check" {
                    return (
                        StatusCode::CONFLICT,
                        Json(json!({
                            "code": "invalid_transition",
                            "message": "the attempt already carries the verdict",
                        })),
                    );
                }
                let attempt = if body["reason"] == "unexpected receipt" {
                    "patt_00000000-0000-7000-8000-000000000099"
                } else {
                    body["attempt_id"].as_str().unwrap()
                };
                (
                    StatusCode::OK,
                    Json(json!({
                        "node_id": NODE,
                        "attempt_id": attempt,
                        "verdict": body["verdict"],
                        "adjudicated_at": ADJUDICATED_AT,
                        "applied_by_node": false,
                    })),
                )
            }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let out = adjudicate(
        &base,
        &store,
        ATTEMPT,
        "failed_known",
        "provider audit shows no request",
        &["--json"],
    )
    .await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        json!({
            "node_id": NODE, "attempt_id": ATTEMPT, "verdict": "failed_known",
            "adjudicated_at": ADJUDICATED_AT, "applied_by_node": false,
        })
    );
    assert_eq!(
        requests.lock().unwrap()[0],
        (
            ACTOR.to_owned(),
            json!({
                "tenant_id": TENANT, "node_id": NODE, "attempt_id": ATTEMPT,
                "verdict": "failed_known", "reason": "provider audit shows no request",
            })
        )
    );

    let out = adjudicate(
        &base,
        &store,
        SECOND_ATTEMPT,
        "completed",
        "provider audit shows the completed request",
        &[],
    )
    .await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains(&format!("recorded completed for attempt {SECOND_ATTEMPT}")));
    assert!(text.contains("Awaiting node reconciliation."));

    let out = adjudicate(
        &base,
        &store,
        ATTEMPT,
        "failed_known",
        "repeat the check",
        &[],
    )
    .await;
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("409 invalid_transition"));

    let out = adjudicate(
        &base,
        &store,
        ATTEMPT,
        "failed_known",
        "unexpected receipt",
        &["--json"],
    )
    .await;
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("adjudication receipt does not match"));
    assert_eq!(requests.lock().unwrap().len(), 4);
    server.abort();
}
