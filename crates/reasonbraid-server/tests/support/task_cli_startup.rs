//! Active Task identity reentry through the shipped CLI and real server.
//! Setup uses public enrollment/Node APIs; no Task, VM or provider executes.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use super::*;
use reasonbraid_node::{
    decode_identity_hex, persist_workload_identity, GuestTaskWorkerConfig, NodeChannel,
    GUEST_TASK_PROFILE,
};
use std::fs;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::time::Duration;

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

async fn token(
    client: &reqwest::Client,
    server: &TestServer,
    human: &str,
    tenant: &str,
    role: &str,
) -> Value {
    let response = client
        .post(format!("{}/v1/nodes/enroll-tokens", server.base_url()))
        .header(PRINCIPAL_HEADER, human)
        .json(&json!({"tenant_id":tenant,"node_id":role,"host_claim":"task-cli-startup"}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

fn configuration(fixture: &Fixture) -> String {
    let root = reasonbraid_core::repository_root().unwrap();
    let base = fixture
        .path()
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap();
    let config = json!({
        "version":1,
        "turn":{"lifetime_ms":25000,"limits":{"calls":2,"input_tokens":4096,
            "output_tokens":4096,"wall_clock_seconds":30,
            "request_bytes":262144,"response_bytes":262144}},
        "guest":{"runtime_profile":format!("{base}/unopened/runtime.json"),
            "artifacts":format!("{base}/unopened/artifacts"),"host_control_port":4312,
            "lifetime_ms":18000},
        "call":{"provider_profile":format!("{base}/unopened/provider.json"),
            "fixture_port":4313,"lifetime_ms":5000,"limits":{"calls":1,
                "input_tokens":2048,"output_tokens":2048,"wall_clock_seconds":10,
                "request_bytes":131072,"response_bytes":131072}},
        "certificate":format!("{base}/unopened/certificate.pem")
    });
    let path = fixture.join("worker.json");
    fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    path.strip_prefix(root).unwrap().to_str().unwrap().into()
}

async fn cli(
    fixture: &Fixture,
    node: &Node,
    server: &TestServer,
    config: &str,
    enrollment: Option<&Value>,
) -> (i32, String) {
    let root = reasonbraid_core::repository_root().unwrap();
    let name = if enrollment.is_some() {
        "fresh-token"
    } else {
        "no-token"
    };
    let log_path = fixture.join(format!("{name}.log"));
    let output = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&log_path)
        .unwrap();
    let mut command = tokio::process::Command::new(root.join("target/release/rb-node"));
    command
        .kill_on_drop(true)
        .arg("--journal")
        .arg(node.journal().path())
        .args([
            "--server",
            &server.base_url(),
            "--node-id",
            node.node_id(),
            "--host-claim",
            "task-cli-startup",
            "--guest-task-config",
            config,
        ]);
    if let Some(token) = enrollment {
        command.args([
            "--enroll-token",
            token["token_id"].as_str().unwrap(),
            "--enroll-nonce",
            token["nonce"].as_str().unwrap(),
        ]);
    }
    let mut child = command
        .stdout(output.try_clone().unwrap())
        .stderr(output)
        .spawn()
        .unwrap();
    let status = match tokio::time::timeout(Duration::from_secs(15), child.wait()).await {
        Ok(status) => status.unwrap(),
        Err(_) => {
            child.start_kill().unwrap();
            let status = child.wait().await.unwrap();
            panic!("Task CLI failed to return normally; reaped {status}");
        }
    };
    let log = fs::read_to_string(log_path).unwrap();
    println!("Task CLI {name} exit={status}:\n{log}");
    assert!(!log.contains("panicked at"), "{log}");
    (status.code().unwrap(), log)
}

async fn enrolled_task_node(
    client: &reqwest::Client,
    server: &TestServer,
    owner: &Value,
    role: &str,
    fixture: &Fixture,
    path: &str,
) -> (Node, Vec<u8>, Vec<u8>) {
    let tenant = owner["tenant_id"].as_str().unwrap();
    let human = owner["principal_id"].as_str().unwrap();
    let settings = GuestTaskWorkerConfig::load_file(path).unwrap();
    let preparation = settings.preparation();
    let guest = preparation.guest();
    let call = preparation.policy();
    // Explicit public-API setup of the shipped Task mode's declared metadata.
    // This is not a completed Task/CLI execution or a Native restart witness.
    let declaration = json!({
        "mode":"guest_task", "profile":GUEST_TASK_PROFILE,"version":1,
        "transport":"synthetic-loopback-tls","lineage":"configured-only",
        "turn":{"lifetime_ms":settings.lifetime().as_millis(),
            "limits":settings.limits().dimensions(),
            "request_bytes":settings.limits().request_bytes(),
            "response_bytes":settings.limits().response_bytes()},
        "guest_lifetime_ms":guest.lifetime_ms(),
        "call_lifetime_ms":call.lifetime_ms(),
        "call_limits":call.maximum().dimensions(),
        "call_request_bytes":call.maximum().request_bytes(),
        "call_response_bytes":call.maximum().response_bytes(),
    });
    let first = token(client, server, human, tenant, role).await;
    let enrolled = NodeChannel::for_enrollment(server.base_url(), role.into())
        .enroll_with_facts(
            first["token_id"].as_str().unwrap(),
            role,
            "task-cli-startup",
            first["nonce"].as_str().unwrap(),
            Some("synthetic-loopback"),
            Some("reasonbraid-probe-model"),
            Some("codex-0.160.0-serial-task"),
            Some(&declaration),
        )
        .await
        .unwrap();
    let cert = decode_identity_hex(enrolled["cert_der"].as_str().unwrap()).unwrap();
    let key = decode_identity_hex(enrolled["key_der"].as_str().unwrap()).unwrap();
    let journal = fixture.join("node.db");
    persist_workload_identity(&journal, &cert, &key).unwrap();
    let node = Node::open(
        &journal,
        &server.base_url(),
        role.into(),
        cert.clone(),
        key_from_der(&key),
    )
    .await
    .unwrap();
    node.reconcile().await.unwrap();
    (node, cert, key)
}

#[tokio::test]
#[ignore = "shipped release CLI/real public active Task identity reentry; no Task execution or VM"]
async fn configured_task_cli_fresh_forms_refuse_real_active_identity() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"task-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let human = owner["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"task-worker","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let fixture = journal_fixture("real-task-cli-reentry");
    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let path = configuration(&fixture);
    let (node, cert, key) =
        enrolled_task_node(&client, &server, &owner, role, &fixture, &path).await;
    let journal = fixture.join("node.db");
    let lease: Value = sqlx::query_scalar("SELECT to_jsonb(l) FROM node_leases l WHERE node_id=$1")
        .bind(role)
        .fetch_one(&pool)
        .await
        .unwrap();
    let journal_before = fs::read(&journal).unwrap();
    let (code, output) = cli(&fixture, &node, &server, &path, None).await;
    assert_eq!(code, 2, "{output}");
    assert!(
        output.contains("required arguments were not provided"),
        "{output}"
    );
    assert!(
        output.contains("--enroll-token") && output.contains("--enroll-nonce"),
        "{output}"
    );
    let fresh = token(&client, &server, human, tenant, role).await;
    let (code, output) = cli(&fixture, &node, &server, &path, Some(&fresh)).await;
    assert_eq!(code, 1, "{output}");
    assert!(
        output.contains("enrollment failed") && output.contains("the node is already enrolled"),
        "{output}"
    );
    assert!(!output.contains("reconciled with"), "{output}");
    assert_eq!(fs::read(fixture.join("cert.der")).unwrap(), cert);
    assert_eq!(fs::read(fixture.join("key.der")).unwrap(), key);
    assert_eq!(fs::read(&journal).unwrap(), journal_before);
    assert!(!fixture.join("unopened").exists());
    assert!(node.journal().pending_attempts().await.unwrap().is_empty());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .pending_operations()
        .await
        .unwrap()
        .is_empty());
    let after: Value = sqlx::query_scalar("SELECT to_jsonb(l) FROM node_leases l WHERE node_id=$1")
        .bind(role)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(after, lease);
    let rows: Value = sqlx::query_scalar("SELECT jsonb_build_object('enrolled',(SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND decision='enrolled'),'refused',(SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND decision='refused'),'certificates',(SELECT count(*) FROM node_certificates WHERE node_id=$1),'active_certificates',(SELECT count(*) FROM node_certificates WHERE node_id=$1 AND revoked_at IS NULL AND expires_at>clock_timestamp()),'incarnations',(SELECT count(*) FROM incarnations WHERE node_id=$1),'fresh_unused',(SELECT used_at IS NULL FROM node_enrollment_tokens WHERE token_id=$2))")
        .bind(role).bind(fresh["token_id"].as_str().unwrap()).fetch_one(&pool).await.unwrap();
    assert_eq!(
        rows,
        json!({"enrolled":1,"refused":1,"certificates":1,
        "active_certificates":1,"incarnations":1,"fresh_unused":true})
    );
    println!("Task active-identity reentry refused through actual shipped CLI: no-token2/fresh-token200 then active-node401/exit1; original identity/journal/lease unchanged, one enrollment/cert/incarnation, fresh token unused. Public setup only, no Task/VM/provider/completed-cycle qualification.");
    drop(node);
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}

#[path = "task_cli_startup/resume.rs"]
mod resume;

#[path = "task_cli_startup/context_entry.rs"]
mod context_entry;
