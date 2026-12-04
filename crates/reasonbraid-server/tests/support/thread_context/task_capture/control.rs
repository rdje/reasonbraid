//! Real original context/control/source custody; no guest/provider process.
use super::*;
use reasonbraid_node::{GuestTaskPhase, HostGuestConfig, PreparedHostGuest};
use std::io;

fn handshake(node: &Node) -> reasonbraid_node::HandshakeRequest {
    reasonbraid_node::HandshakeRequest {
        channel_version: 9,
        node_id: node.node_id().into(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    }
}
async fn db(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}
fn typed(error: &io::Error) -> &Error {
    error
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<Error>())
        .expect("actual original typed context cause")
}
fn sources() -> reasonbraid_node::GuestWorkerSources {
    // Labels only: preparation holds the actual fixed source/interpreter; it
    // never opens these runtime/profile paths and starts no process.
    HostGuestConfig::new(
        "target/context-r1557/profile.json",
        "target/context-r1557/assets",
        1,
        1,
    )
    .unwrap()
    .prepare_task_broker_sources()
    .unwrap()
}
fn frame_bytes(control: &reasonbraid_node::GuestTurnControl) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (index, frame) in control.task_input_frames().unwrap().into_iter().enumerate() {
        assert!(frame.len() <= reasonbraid_node::HOST_CONTROL_FRAME_BYTES + 4);
        let size = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
        assert_eq!(size, frame.len() - 4);
        let value: Value = serde_json::from_slice(&frame[4..]).unwrap();
        assert_eq!(value["protocol"], 4);
        assert_eq!(value["kind"], "guest_task_input");
        assert_eq!(value["scope_id"], control.scope().scope_id);
        assert_eq!(value["sequence"], index + 1);
        assert_eq!(value["offset"], bytes.len());
        assert_eq!(
            value["total_bytes"],
            control.task_run().unwrap().encoded_payload().len()
        );
        let hex = value["data_hex"].as_str().unwrap();
        for position in (0..hex.len()).step_by(2) {
            bytes.push(u8::from_str_radix(&hex[position..position + 2], 16).unwrap());
        }
    }
    bytes
}
async fn unchanged(node: &Node, local: &LocalBudget, prepared: &PreparedHostGuest) {
    assert_eq!(local.consumed().await, prepared.turn().parent().dimensions);
    assert_eq!(
        node.journal()
            .attempt_summary(&prepared.scope().attempt_id)
            .await
            .unwrap()
            .status,
        "dispatched"
    );
    assert_eq!(
        node.journal()
            .attempt_history(&prepared.scope().attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&prepared.scope().scope_id)
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn original_context_control_keeps_exact_frames_source_input_pair_cut_and_legacy() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let http = reqwest::Client::new();
    let owner = enroll(
        &http,
        &server,
        json!({"kind":"human","name":"context-control-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let (_fixture, node) = enrolled_node(&http, &server, &owner, true).await;
    let thread = assigned(&http, &server, &owner, &node).await;
    let path = format!("/v1/threads/{thread}/commands");
    let secret = "other participant blind text must not cross this control";
    command(
        &http,
        &server,
        owner["principal_id"].as_str().unwrap(),
        &path,
        "thread.contribute",
        json!({"tenant_id":tenant,"content":secret}),
    )
    .await;
    let words = "own literal contribution 雪 \"quotes\"\n$(do-not-run); provider-looking text";
    let contribution = command(
        &http,
        &server,
        node.node_id(),
        &path,
        "thread.contribute",
        json!({"tenant_id":tenant,"content":words}),
    )
    .await;
    let challenge = command(&http,&server,node.node_id(),&path,"thread.challenge",json!({"tenant_id":tenant,"target_event_id":contribution["event_id"],"content":"check original reasoning"})).await;
    node.reconcile().await.unwrap();
    let (local, mut captured) = prepared(&node, &thread, WorkKind::Revise, 20).await;
    captured.capture_context().await.unwrap();
    let frozen = captured.run().unwrap().encoded_payload().to_vec();
    let scope = captured.scope().clone();
    let mut attachment = captured.attach().unwrap();
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    let control = attachment
        .into_active()
        .unwrap()
        .prepare_guest_control()
        .unwrap();
    assert_eq!(control.scope().scope_id, scope.scope_id);
    assert_eq!(frame_bytes(&control), frozen);
    let run = control.task_run().unwrap();
    assert_eq!(run.request().payload["version"], 2);
    assert_eq!(
        run.request().payload["work"]["target_event_id"],
        challenge["event_id"]
    );
    assert!(String::from_utf8_lossy(&frozen).contains("own literal contribution"));
    assert!(!String::from_utf8_lossy(&frozen).contains(secret));
    assert!(reasonbraid_node::GuestTaskRun::try_from(&run.request()).is_err());
    let mut request = json!({"model":"synthetic","input":[
        {"role":"user","content":[{"type":"input_text","text":"earlier environment"}]},
        {"role":"user","content":[{"type":"input_text","text":std::str::from_utf8(&frozen).unwrap()}]}
    ]});
    assert!(run.matches_source_request(&serde_json::to_vec(&request).unwrap()));
    request["input"][1]["content"][0]["text"] = json!("replacement context");
    assert!(!run.matches_source_request(&serde_json::to_vec(&request).unwrap()));
    control.check_original_task().await.unwrap();
    let journal = db(&node).await;
    let command_id = scope.binding["command_id"].as_str().unwrap();
    let raw: String = sqlx::query_scalar("SELECT payload FROM commands WHERE command_id=?")
        .bind(command_id)
        .fetch_one(&journal)
        .await
        .unwrap();
    let original: reasonbraid_core::WorkItem = serde_json::from_str(&raw).unwrap();
    assert!(run.matches_work_data(&original));
    let mut metadata = original.clone();
    metadata.allow_possible_duplicate = !metadata.allow_possible_duplicate;
    assert!(
        run.matches_work_data(&metadata),
        "metadata match is DATA only"
    );
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(serde_json::to_string(&metadata).unwrap())
        .bind(command_id)
        .execute(&journal)
        .await
        .unwrap();
    assert!(control.check_original_task().await.is_err());
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(&raw)
        .bind(command_id)
        .execute(&journal)
        .await
        .unwrap();
    control.check_original_task().await.unwrap();
    // Repeated conversion moves this same original evidence, never a copy.
    let task = control.into_task().unwrap();
    task.check_original().await.unwrap();
    let control = task.prepare_guest_control().unwrap();
    assert_eq!(frame_bytes(&control), frozen);
    let prepared_source = control.prepare_guest_worker(sources()).unwrap();
    prepared_source.check_startup_admission().await.unwrap();
    let writer = journal.begin_with("BEGIN IMMEDIATE").await.unwrap();
    assert!(tokio::time::timeout(
        Duration::from_millis(40),
        prepared_source.check_startup_admission()
    )
    .await
    .is_err());
    writer.rollback().await.unwrap();
    prepared_source.check_startup_admission().await.unwrap();
    unchanged(&node, &local, &prepared_source).await;
    let writer = journal.begin_with("BEGIN IMMEDIATE").await.unwrap();
    {
        let check = prepared_source.check_startup_admission();
        tokio::pin!(check);
        assert!(tokio::time::timeout(Duration::from_millis(40), &mut check)
            .await
            .is_err());
        node.channel().handshake(&handshake(&node)).await.unwrap();
        writer.rollback().await.unwrap();
        let error = check.await.unwrap_err();
        assert!(matches!(
            typed(&error),
            Error::Context(ThreadContextError::SessionChanged)
        ));
    }
    assert!(matches!(
        typed(&prepared_source.check().unwrap_err()),
        Error::Context(ThreadContextError::SessionChanged)
    ));
    unchanged(&node, &local, &prepared_source).await;
    journal.close().await;

    let (_cut_fixture, cut_node) = enrolled_node(&http, &server, &owner, true).await;
    let cut_thread = assigned(&http, &server, &owner, &cut_node).await;
    let (cut_local, mut cut) = prepared(&cut_node, &cut_thread, WorkKind::Contribute, 3).await;
    cut.capture_context().await.unwrap();
    let mut attachment = cut.attach().unwrap();
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    let prepared_source = attachment
        .into_active()
        .unwrap()
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(sources())
        .unwrap();
    let journal = db(&cut_node).await;
    let writer = journal.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let error = prepared_source.check_startup_admission().await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(matches!(typed(&error), Error::Deadline));
    writer.rollback().await.unwrap();
    unchanged(&cut_node, &cut_local, &prepared_source).await;
    journal.close().await;

    let (_fence_fixture, fence_node) = enrolled_node(&http, &server, &owner, true).await;
    let fence_thread = assigned(&http, &server, &owner, &fence_node).await;
    let (fence_local, mut fenced) =
        prepared(&fence_node, &fence_thread, WorkKind::Contribute, 20).await;
    fenced.capture_context().await.unwrap();
    let mut attachment = fenced.attach().unwrap();
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    let active = attachment.into_active().unwrap();
    let fence_scope = active.scope().scope_id.clone();
    let frozen = active.run().encoded_payload().to_vec();
    fence_node
        .channel()
        .handshake(&handshake(&fence_node))
        .await
        .unwrap();
    let (error, returned) = active.prepare_guest_control().unwrap_err().into_parts();
    assert!(matches!(
        typed(&error),
        Error::Context(ThreadContextError::SessionChanged)
    ));
    assert_eq!(returned.scope().scope_id, fence_scope);
    assert_eq!(returned.run().encoded_payload(), frozen);
    assert_eq!(
        returned.turn().parent().dimensions,
        fence_local.consumed().await
    );

    let (_legacy_fixture, legacy_node) = enrolled_node(&http, &server, &owner, true).await;
    let legacy_thread = assigned(&http, &server, &owner, &legacy_node).await;
    let (legacy_local, legacy) =
        prepared(&legacy_node, &legacy_thread, WorkKind::Contribute, 20).await;
    let (root, empty) = legacy.into_parts();
    assert!(empty.is_none());
    let scope = root.scope().clone();
    let item = legacy_node
        .journal()
        .work_items()
        .await
        .unwrap()
        .into_iter()
        .find(|i| i.thread_id == legacy_thread)
        .unwrap();
    let work = serde_json::from_str(&item.payload).unwrap();
    let run = reasonbraid_node::GuestTaskRun::from_work(&work, scope.deadline.into()).unwrap();
    let mut legacy = reasonbraid_node::prepare_guest_task(
        root,
        &run.request(),
        scope.binding["operation_id"].as_str().unwrap(),
    )
    .unwrap()
    .attach();
    assert_eq!(legacy.begin().await, GuestTaskPhase::Active);
    let control = legacy
        .into_active()
        .unwrap()
        .prepare_guest_control()
        .unwrap();
    assert_eq!(frame_bytes(&control), run.encoded_payload());
    assert_eq!(
        reasonbraid_node::GuestTaskRun::try_from(&control.task_run().unwrap().request()).unwrap(),
        run
    );
    let prepared_source = control.prepare_guest_worker(sources()).unwrap();
    prepared_source.check_startup_admission().await.unwrap();
    legacy_node
        .channel()
        .handshake(&handshake(&legacy_node))
        .await
        .unwrap();
    // Legacy1 has no context pair requirement; existing original-work checks remain.
    prepared_source.check_startup_admission().await.unwrap();
    unchanged(&legacy_node, &legacy_local, &prepared_source).await;
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}
