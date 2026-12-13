//! Operator CLI controls against an owned loopback origin.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Output;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::{
    routing::{get, post},
    Json, Router,
};
use reasonbraid_cli::{StateFile, StoredPrincipal};
use reasonbraid_core::fixture::Fixture;
use serde_json::{json, Value};

const ACTOR: &str = "hpr_00000000-0000-7000-8000-000000000001";
const TENANT: &str = "ten_00000000-0000-7000-8000-000000000002";
const NODE: &str = "nod_00000000-0000-7000-8000-000000000003";
const ATTEMPT: &str = "patt_00000000-0000-7000-8000-000000000004";
const SECOND_ATTEMPT: &str = "patt_00000000-0000-7000-8000-000000000005";
const ADJUDICATED_AT: &str = "2026-12-13T21:40:00.123456+00:00";

async fn run_node(base: &str, store: &Path, subcommand: &str, args: &[&str]) -> Output {
    let mut cli = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb"));
    cli.env("REASONBRAID_CLI_STATE", store)
        .kill_on_drop(true)
        .args(["--server", base, "node", subcommand, "--as", "operator"])
        .args(args);
    tokio::time::timeout(Duration::from_secs(15), cli.output())
        .await
        .expect("the CLI returns within the test deadline")
        .expect("run the CLI")
}

async fn adjudicate(
    base: &str,
    store: &Path,
    attempt: &str,
    verdict: &str,
    reason: &str,
    options: &[&str],
) -> Output {
    let mut args = vec![
        "--node",
        NODE,
        "--attempt",
        attempt,
        "--verdict",
        verdict,
        "--reason",
        reason,
    ];
    args.extend_from_slice(options);
    run_node(base, store, "adjudicate", &args).await
}

fn save_operator(store: &Path) {
    save_principal(
        store,
        StoredPrincipal {
            kind: "human".into(),
            id: ACTOR.into(),
            tenant: TENANT.into(),
            server: None,
        },
    );
}

fn save_principal(store: &Path, principal: StoredPrincipal) {
    let state = StateFile {
        version: 3,
        principals: [("operator".into(), principal)].into(),
        ..StateFile::default()
    };
    state.save(store).unwrap();
}

#[tokio::test]
async fn adjudication_uses_the_saved_tenant_and_reports_the_exact_verdict() {
    let fixture = Fixture::create("operator-cli", "adjudication").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let store = fixture.join("state");
    save_operator(&store);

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

#[tokio::test]
async fn node_presence_uses_the_saved_tenant_and_preserves_known_offline_nodes() {
    const OTHER_NODE: &str = "nod_00000000-0000-7000-8000-000000000006";
    const OTHER_TENANT: &str = "ten_00000000-0000-7000-8000-000000000007";
    let fixture = Fixture::create("operator-cli", "node-presence").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let store = fixture.join("state");
    save_operator(&store);

    let body = json!({"tenant_id": TENANT, "nodes": [
        {"node_id": NODE, "state": "offline", "online": false,
         "last_seen_at": "2026-12-13T20:00:00+00:00", "lease_expires_at": "2026-12-13T20:01:00+00:00",
         "hold": "manual_only", "backlog": {"undelivered": 2, "cap": 64},
         "region": "remote", "route": "closed", "route_refusal": "region link is closed"},
        {"node_id": OTHER_NODE, "state": "offline", "online": false,
         "last_seen_at": null, "lease_expires_at": null,
         "hold": null, "backlog": {"undelivered": 0, "cap": 64},
         "region": "home", "route": "open", "route_refusal": null},
    ]});
    let response = body.clone();
    let app = Router::new().route(
        "/v1/admin/nodes/presence",
        get(
            move |headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                let response = response.clone();
                async move {
                    assert_eq!(headers["x-reasonbraid-principal"], ACTOR);
                    match query["tenant_id"].as_str() {
                        TENANT => Json(response),
                        OTHER_TENANT => Json(json!({"tenant_id": OTHER_TENANT, "nodes": []})),
                        _ => panic!("unexpected tenant query: {query:?}"),
                    }
                }
            },
        ),
    );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let out = run_node(&base, &store, "presence", &[]).await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains(&format!("{NODE} — offline — last seen 2026-12-13T20:00:00+00:00 — lease expires 2026-12-13T20:01:00+00:00")));
    assert!(text.contains(&format!(
        "{OTHER_NODE} — offline — last seen unrecorded — lease expires unrecorded"
    )));
    assert!(text.contains("hold: manual_only\n    undelivered backlog: 2/64\n    route: closed (region remote)\n    route refusal: region link is closed"));

    let out = run_node(&base, &store, "presence", &["--json"]).await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(serde_json::from_slice::<Value>(&out.stdout).unwrap(), body);

    let out = run_node(&base, &store, "presence", &["--tenant", OTHER_TENANT]).await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("tenant {OTHER_TENANT}'s enrolled nodes (0):\n")
    );
    server.abort();
}

#[tokio::test]
async fn exact_node_presence_uses_the_caller_bound_route() {
    const ROLE: &str = "rol_00000000-0000-7000-8000-000000000008";
    const UNKNOWN: &str = "nod_00000000-0000-7000-8000-000000000009";
    let fixture = Fixture::create("operator-cli", "exact-node-presence").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let store = fixture.join("state");
    save_principal(
        &store,
        StoredPrincipal {
            kind: "role".into(),
            id: ROLE.into(),
            tenant: TENANT.into(),
            server: Some(base.clone()),
        },
    );

    let body = json!({
        "node_id": NODE, "state": "held", "online": true, "suspended": false,
        "hold": "manual_only", "last_seen_at": "2026-12-13T21:40:00+00:00",
        "lease_expires_at": "2026-12-13T21:41:00+00:00",
    });
    let response = body.clone();
    let app = Router::new().route(
        "/v1/nodes/presence",
        get(
            move |headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| {
                let response = response.clone();
                async move {
                    assert_eq!(headers["x-reasonbraid-principal"], ROLE);
                    assert_eq!(query.len(), 1, "the node route derives the tenant");
                    match query["node_id"].as_str() {
                        NODE => (StatusCode::OK, Json(response)),
                        UNKNOWN => (
                            StatusCode::NOT_FOUND,
                            Json(json!({
                                "code": "unknown_node", "message": "no visible node with that ID",
                            })),
                        ),
                        _ => panic!("unexpected node query: {query:?}"),
                    }
                }
            },
        ),
    );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let out = run_node(&base, &store, "presence", &["--node", NODE]).await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains(&format!("{NODE} — held — last seen 2026-12-13T21:40:00+00:00 — lease expires 2026-12-13T21:41:00+00:00")));
    assert!(text.contains("hold: manual_only"));

    let out = run_node(&base, &store, "presence", &["--node", NODE, "--json"]).await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(serde_json::from_slice::<Value>(&out.stdout).unwrap(), body);

    let out = run_node(&base, &store, "presence", &["--node", UNKNOWN]).await;
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("404 unknown_node"));

    let out = run_node(
        &base,
        &store,
        "presence",
        &["--node", NODE, "--tenant", TENANT],
    )
    .await;
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be used with"));
    server.abort();
}
