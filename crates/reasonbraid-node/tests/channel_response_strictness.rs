//! Actual enrollment/rotation HTTP readers: ADR-036's strict current core.
//! The stub supplies bytes only; it qualifies no token, certificate or server effect.

use std::time::Duration;

use axum::{http::StatusCode, routing::post, Router};
use reasonbraid_node::{ChannelError, NodeChannel};
use serde_json::{json, Value};

const NODE: &str = "nod_00000000-0000-7000-8000-000000000001";

struct Server {
    base_url: String,
    task: tokio::task::JoinHandle<()>,
}

impl Server {
    async fn start(path: &str, body: String) -> Self {
        let router = Router::new().route(
            path,
            post(move || {
                let body = body.clone();
                async move { (StatusCode::OK, [("content-type", "application/json")], body) }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Self { base_url, task }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn enrollment() -> Value {
    json!({
        "node_id": NODE,
        "host_id": "hst_example",
        "cert_der": "00",
        "key_der": "00",
        "cert_fingerprint": "fingerprint",
        "cert_expires_at": "2030-01-01T01:00:00+01:00"
    })
}

async fn enroll(body: String, facts: bool) -> Result<Value, ChannelError> {
    let server = Server::start("/v1/nodes/enroll", body).await;
    let channel = NodeChannel::for_enrollment(&server.base_url, NODE.to_string());
    tokio::time::timeout(Duration::from_secs(5), async {
        if facts {
            channel
                .enroll_with_facts(
                    "token",
                    NODE,
                    "host",
                    "nonce",
                    Some("provider"),
                    Some("model"),
                    Some("harness"),
                    Some(&json!({"mode": "test"})),
                )
                .await
        } else {
            channel.enroll("token", NODE, "host", "nonce").await
        }
    })
    .await
    .expect("the local response completes within its bound")
}

fn malformed(result: Result<Value, ChannelError>, reason: &str) {
    match result {
        Err(ChannelError::Malformed(detail)) => assert!(detail.contains(reason), "{detail}"),
        other => panic!("expected malformed response containing {reason:?}, got {other:?}"),
    }
}

#[tokio::test]
async fn both_enrollment_paths_refuse_an_unknown_core_field() {
    let mut body = enrollment();
    body["forged_authority"] = json!(true);
    for facts in [false, true] {
        malformed(
            enroll(body.to_string(), facts).await,
            "unknown field `forged_authority`",
        );
    }
}

#[tokio::test]
async fn valid_enrollment_returns_the_original_json_without_normalizing_it() {
    for facts in [false, true] {
        for optional in [false, true] {
            let mut body = enrollment();
            if optional {
                body["incarnation_id"] = Value::Null;
                body["extensions"] = json!({"vendor.note": {"supported": false}});
            }
            assert_eq!(enroll(body.to_string(), facts).await.unwrap(), body);
        }
    }
}

#[tokio::test]
async fn enrollment_refuses_duplicate_and_malformed_required_fields() {
    let original = enrollment().to_string();
    let duplicate = format!("{{\"node_id\":\"duplicate\",{}", &original[1..]);
    malformed(enroll(duplicate, false).await, "duplicate field `node_id`");
    let mut wrong_type = enrollment();
    wrong_type["cert_der"] = json!(17);
    malformed(enroll(wrong_type.to_string(), false).await, "invalid type");
    let mut invalid_expiry = enrollment();
    invalid_expiry["cert_expires_at"] = json!("2030-01-01T01:00:00+24:00");
    malformed(
        enroll(invalid_expiry.to_string(), false).await,
        "invalid UTC timestamp",
    );
    let mut missing = enrollment();
    missing.as_object_mut().unwrap().remove("host_id");
    malformed(
        enroll(missing.to_string(), true).await,
        "missing field `host_id`",
    );
}

#[tokio::test]
async fn rotation_refuses_an_unknown_core_field_before_decoding_key_material() {
    let mut body = enrollment();
    body.as_object_mut().unwrap().remove("host_id");
    body["forged_authority"] = json!(true);
    let server = Server::start("/v1/nodes/rotate", body.to_string()).await;
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let channel = NodeChannel::new(&server.base_url, NODE.to_string(), vec![0], key);
    let result = tokio::time::timeout(Duration::from_secs(5), channel.rotate())
        .await
        .unwrap();
    match result {
        Err(ChannelError::Malformed(detail)) => assert!(
            detail.contains("unknown field `forged_authority`"),
            "{detail}"
        ),
        other => {
            panic!("expected the actual rotation reader's unknown-field refusal, got {other:?}")
        }
    }
}
