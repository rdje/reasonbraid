//! Real public enrollment and signed sessions; declaration checking grants no work.
use super::*;
use axum::{
    body::{to_bytes, Body},
    extract::State,
    middleware::{self, Next},
    response::Response,
};
use reasonbraid_node::{NodeChannel, StartupDeclaration, StartupDeclarationError as Error};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

#[derive(Default)]
struct Gate {
    mode: AtomicUsize,
    arrived: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
async fn observe(
    State(gate): State<Arc<Gate>>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let selected = request.uri().path() == "/v1/nodes/startup-declaration";
    let response = next.run(request).await;
    if !selected || response.status() != 200 {
        return response;
    }
    match gate.mode.swap(0, Ordering::SeqCst) {
        1 => {
            gate.arrived.notify_one();
            gate.release.notified().await;
            response
        }
        2 => {
            let (parts, body) = response.into_parts();
            let mut data: Value =
                serde_json::from_slice(&to_bytes(body, 2048).await.unwrap()).unwrap();
            data["declaration_sha256"] = json!("incorrect");
            let mut response = Response::from_parts(parts, Body::from(data.to_string()));
            response
                .headers_mut()
                .remove(axum::http::header::CONTENT_LENGTH);
            response
        }
        3 => {
            let (mut parts, _) = response.into_parts();
            parts.headers.remove(axum::http::header::CONTENT_LENGTH);
            Response::from_parts(parts, Body::from(vec![b' '; 2049]))
        }
        _ => response,
    }
}
fn handshake(node: &str, version: u32) -> reasonbraid_node::HandshakeRequest {
    reasonbraid_node::HandshakeRequest {
        channel_version: version,
        node_id: node.into(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    }
}
async fn enroll(client: &reqwest::Client, server: &TestServer, body: Value) -> Value {
    let response = client
        .post(format!("{}/v1/enrollments", server.base_url()))
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}
async fn raw(client: &reqwest::Client, server: &TestServer, body: &Value) -> u16 {
    client
        .post(format!(
            "{}/v1/nodes/startup-declaration",
            server.base_url()
        ))
        .json(body)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
async fn authenticated_declaration_checks_bound_selection_and_current_session() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let gate = Arc::new(Gate::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = api_router(pool.clone())
        .merge(node_router(
            pool.clone(),
            Arc::new(ensure_server_ca(&pool).await.unwrap()),
        ))
        .layer(middleware::from_fn_with_state(gate.clone(), observe));
    let server = TestServer {
        addr,
        handle: tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        }),
    };
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"startup-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"startup-worker","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let response = client
        .post(format!("{}/v1/nodes/enroll-tokens", server.base_url()))
        .header(PRINCIPAL_HEADER, owner["principal_id"].as_str().unwrap())
        .json(&json!({"tenant_id":tenant,"node_id":role,"host_claim":"startup-worker"}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let token: Value = response.json().await.unwrap();
    let config = json!({"mode":"configured-only","selection":{"calls":1,"label":"原文\r\n"}});
    let enrollment = NodeChannel::for_enrollment(server.base_url(), role.into())
        .enroll_with_facts(
            token["token_id"].as_str().unwrap(),
            role,
            "startup-worker",
            token["nonce"].as_str().unwrap(),
            Some("synthetic"),
            Some("probe"),
            Some("fixed"),
            Some(&config),
        )
        .await
        .unwrap();
    let cert =
        reasonbraid_node::decode_identity_hex(enrollment["cert_der"].as_str().unwrap()).unwrap();
    let key =
        reasonbraid_node::decode_identity_hex(enrollment["key_der"].as_str().unwrap()).unwrap();
    let channel = NodeChannel::new(server.base_url(), role.into(), cert, key_from_der(&key));
    let selection = StartupDeclaration::new("synthetic", "probe", "fixed", &config).unwrap();
    assert_eq!(
        channel
            .check_startup_declaration(&selection)
            .await
            .unwrap_err(),
        Error::NotAuthenticated
    );
    assert!(StartupDeclaration::new("", "probe", "fixed", &config).is_err());
    assert!(StartupDeclaration::new(
        "synthetic",
        "probe",
        "fixed",
        &json!({"large":"x".repeat(4096)})
    )
    .is_err());
    let signed = channel.handshake(&handshake(role, 9)).await.unwrap();
    let check = channel.check_startup_declaration(&selection).await.unwrap();
    assert!(check.matched());
    assert_eq!(check.lease_epoch(), signed.lease_epoch);
    assert_eq!(
        check.incarnation_id().to_string(),
        enrollment["incarnation_id"].as_str().unwrap()
    );
    let mismatch =
        StartupDeclaration::new("synthetic", "probe", "fixed", &json!({"mode":"different"}))
            .unwrap();
    assert!(!channel
        .check_startup_declaration(&mismatch)
        .await
        .unwrap()
        .matched());
    let request = json!({"version":1,"channel_version":9,"node_id":role,
        "fencing_token":signed.fencing_token,"lease_epoch":signed.lease_epoch,
        "declaration":{"provider":"synthetic","model":"probe","harness":"fixed","config":config}});
    for (field, value) in [
        ("fencing_token", json!("wrong")),
        ("node_id", json!("nod_unknown")),
        ("lease_epoch", json!(signed.lease_epoch + 1)),
    ] {
        let mut wrong = request.clone();
        wrong[field] = value;
        assert_eq!(raw(&client, &server, &wrong).await, 401);
    }
    let mut wrong = request.clone();
    wrong["tenant_id"] = json!(tenant);
    assert_eq!(raw(&client, &server, &wrong).await, 400);
    // PostgreSQL JSONB cannot represent NUL, including nested object keys.
    // The published input classifier must keep this permanent caller error400.
    let mut unrepresentable = request.clone();
    unrepresentable["declaration"]["config"] = json!({"nested":{"\u{0000}":"value"}});
    assert_eq!(raw(&client, &server, &unrepresentable).await, 400);
    let mut huge = request.clone();
    huge["declaration"]["config"] = json!({"large":"x".repeat(4096)});
    assert_eq!(raw(&client, &server, &huge).await, 413);
    huge["declaration"]["config"] = json!({"large":"x".repeat(8192)});
    assert_eq!(raw(&client, &server, &huge).await, 413);
    let duplicate = request.to_string().replacen("{", "{\"version\":1,", 1);
    let response = client
        .post(format!(
            "{}/v1/nodes/startup-declaration",
            server.base_url()
        ))
        .header("content-type", "application/json")
        .body(duplicate)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    for mode in [2, 3] {
        gate.mode.store(mode, Ordering::SeqCst);
        assert_eq!(
            channel
                .check_startup_declaration(&selection)
                .await
                .unwrap_err(),
            Error::InvalidResponse
        );
    }
    // Hold an actual committed response, advance through another real signed
    // handshake on this channel family, and then deliver the old valid response.
    gate.mode.store(1, Ordering::SeqCst);
    let pending = {
        let channel = channel.clone();
        let selection = selection.clone();
        tokio::spawn(async move { channel.check_startup_declaration(&selection).await })
    };
    tokio::time::timeout(Duration::from_secs(5), gate.arrived.notified())
        .await
        .unwrap();
    let newer = channel.handshake(&handshake(role, 9)).await.unwrap();
    assert!(newer.lease_epoch > signed.lease_epoch);
    gate.release.notify_one();
    assert_eq!(pending.await.unwrap().unwrap_err(), Error::SessionChanged);
    assert!(channel
        .check_startup_declaration(&selection)
        .await
        .unwrap()
        .matched());
    let previous = channel.handshake(&handshake(role, 8)).await.unwrap();
    assert_eq!(
        channel
            .check_startup_declaration(&selection)
            .await
            .unwrap_err(),
        Error::RequiresChannel9
    );
    let mut previous_request = request.clone();
    previous_request["fencing_token"] = json!(previous.fencing_token);
    previous_request["lease_epoch"] = json!(previous.lease_epoch);
    assert_eq!(raw(&client, &server, &previous_request).await, 401);
    channel.handshake(&handshake(role, 9)).await.unwrap();
    let id = check.incarnation_id().to_string();
    sqlx::query("UPDATE incarnations SET valid_to=clock_timestamp() WHERE incarnation_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        channel
            .check_startup_declaration(&selection)
            .await
            .unwrap_err(),
        Error::Http { status: 404 }
    );
    sqlx::query("UPDATE incarnations SET valid_to=NULL WHERE incarnation_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    let duplicate = reasonbraid_core::AgentIncarnationId::new().to_string();
    sqlx::query("INSERT INTO incarnations(incarnation_id,role_id,tenant_id,provider,model,harness,config,valid_from,node_id) SELECT $2,role_id,tenant_id,provider,model,harness,config,valid_from,node_id FROM incarnations WHERE incarnation_id=$1")
        .bind(&id).bind(&duplicate).execute(&pool).await.unwrap();
    assert_eq!(
        channel
            .check_startup_declaration(&selection)
            .await
            .unwrap_err(),
        Error::Http { status: 500 }
    );
    sqlx::query("DELETE FROM incarnations WHERE incarnation_id=$1")
        .bind(duplicate)
        .execute(&pool)
        .await
        .unwrap();
    assert!(channel
        .check_startup_declaration(&selection)
        .await
        .unwrap()
        .matched());
    let counts: (i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM incarnations WHERE node_id=$1), (SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND decision='enrolled')")
        .bind(role).fetch_one(&pool).await.unwrap();
    assert_eq!(counts, (1, 1));
    sqlx::query("UPDATE node_certificates SET revoked_at=clock_timestamp() WHERE node_id=$1")
        .bind(role)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        channel
            .check_startup_declaration(&selection)
            .await
            .unwrap_err(),
        Error::Http { status: 401 }
    );
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}
