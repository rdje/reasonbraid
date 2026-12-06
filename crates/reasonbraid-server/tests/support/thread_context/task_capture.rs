//! Real public assignment/admission; controlled waits do not fabricate authority.
use super::*;
use axum::{
    extract::State,
    middleware::{self, Next},
    response::Response,
};
use reasonbraid_core::{BudgetDimensions, WorkKind};
use reasonbraid_node::{
    GuestTaskContextError as Error, HostBudgetLimits, LocalBudget, PreparedGuestContextTask,
    ThreadContextError,
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[path = "task_capture/start.rs"]
mod start;

#[cfg(unix)]
#[path = "task_capture/control.rs"]
mod control;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "task_capture/sdk.rs"]
mod sdk;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "task_capture/native.rs"]
mod native;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "task_capture/owning_context_work.rs"]
mod work;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "task_capture/owning_system_context_work.rs"]
mod system_work;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "task_capture/context_worker_route.rs"]
mod worker_route;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "task_capture/system_context_worker_route.rs"]
mod system_worker_route;

#[derive(Default)]
struct Gate {
    hold: AtomicBool,
    arrived: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
async fn observe(
    State(gate): State<Arc<Gate>>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let selected = request.uri().path() == "/v1/nodes/thread-context";
    let response = next.run(request).await;
    if selected && response.status() == 200 && gate.hold.swap(false, Ordering::SeqCst) {
        gate.arrived.notify_one();
        gate.release.notified().await;
    }
    response
}

async fn enrolled_node(
    http: &reqwest::Client,
    server: &TestServer,
    owner: &Value,
    inspect: bool,
) -> (Fixture, Node) {
    let mut actions = json!(["thread_contribute", "thread_invitation_respond"]);
    if inspect {
        actions
            .as_array_mut()
            .unwrap()
            .push(json!("thread_inspect"));
    }
    let role = enroll(http, server, json!({"kind":"role","name":format!("capture-{}", reasonbraid_core::RequestId::new()),"tenant_id":owner["tenant_id"],"actions":actions})).await;
    let node = role["principal_id"].as_str().unwrap();
    let response = http
        .post(format!("{}/v1/nodes/enroll-tokens", server.base_url()))
        .header(PRINCIPAL_HEADER, owner["principal_id"].as_str().unwrap())
        .json(
            &json!({"tenant_id":owner["tenant_id"],"node_id":node,"host_claim":"context-capture"}),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let token: Value = response.json().await.unwrap();
    let enrolled = NodeChannel::for_enrollment(server.base_url(), node.into())
        .enroll_with_facts(
            token["token_id"].as_str().unwrap(),
            node,
            "context-capture",
            token["nonce"].as_str().unwrap(),
            Some("synthetic"),
            Some("probe"),
            Some("fixed"),
            Some(&json!({})),
        )
        .await
        .unwrap();
    let cert =
        reasonbraid_node::decode_identity_hex(enrolled["cert_der"].as_str().unwrap()).unwrap();
    let key = reasonbraid_node::decode_identity_hex(enrolled["key_der"].as_str().unwrap()).unwrap();
    let fixture = journal_fixture("context-capture");
    let node = Node::open(
        &fixture.join("node.db"),
        server.base_url(),
        node.into(),
        cert,
        key_from_der(&key),
    )
    .await
    .unwrap();
    node.reconcile().await.unwrap();
    (fixture, node)
}

async fn assigned(
    http: &reqwest::Client,
    server: &TestServer,
    owner: &Value,
    node: &Node,
) -> String {
    let thread = create(http, server, owner, "independent_panel").await;
    let path = format!("/v1/threads/{thread}/commands");
    command(
        http,
        server,
        owner["principal_id"].as_str().unwrap(),
        &path,
        "thread.invite",
        json!({"tenant_id":owner["tenant_id"],"agent_role":node.node_id()}),
    )
    .await;
    command(
        http,
        server,
        node.node_id(),
        &path,
        "thread.accept_invitation",
        json!({"tenant_id":owner["tenant_id"]}),
    )
    .await;
    node.reconcile().await.unwrap();
    thread
}

fn deadline_after(seconds: u64) -> UtcTimestamp {
    UtcTimestamp::now()
        .checked_add_duration(Duration::from_secs(seconds))
        .expect("fixture deadline is in range")
}

async fn prepared(
    node: &Node,
    thread: &str,
    kind: WorkKind,
    seconds: u64,
) -> (Arc<LocalBudget>, PreparedGuestContextTask) {
    let item = node
        .journal()
        .work_items()
        .await
        .unwrap()
        .into_iter()
        .find(|item| {
            item.thread_id == thread
                && serde_json::from_str::<reasonbraid_core::WorkItem>(&item.payload)
                    .unwrap()
                    .kind
                    == kind
        })
        .expect("actual public dispatch reaches the actual journal");
    let work: reasonbraid_core::WorkItem = serde_json::from_str(&item.payload).unwrap();
    assert!(work.reservation.is_some());
    let local = Arc::new(LocalBudget::new(BudgetDimensions {
        calls: Some(10),
        input_tokens: Some(10000),
        output_tokens: Some(10000),
        wall_clock_seconds: Some(600),
    }));
    let limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(100),
            output_tokens: Some(100),
            wall_clock_seconds: Some(20),
        },
        65536,
        65536,
    )
    .unwrap();
    let root = node
        .prepare_host_work(
            item.operation_id.as_deref().unwrap(),
            limits,
            deadline_after(seconds),
            local.clone(),
        )
        .await
        .unwrap();
    (local, root.prepare_context_task().unwrap())
}

async fn still_prepared(node: &Node, local: &LocalBudget, task: &PreparedGuestContextTask) {
    let scope = task.scope();
    assert_eq!(
        node.journal()
            .attempt_summary(&scope.attempt_id)
            .await
            .unwrap()
            .status,
        "prepared"
    );
    assert!(node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        local.consumed().await,
        task.prepared_turn().parent().dimensions
    );
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
}

#[tokio::test]
async fn original_context_capture_keeps_real_admission_session_cut_and_canceled_owner() {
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
    let http = reqwest::Client::new();
    let owner = enroll(
        &http,
        &server,
        json!({"kind":"human","name":"original-context-owner"}),
    )
    .await;
    let (_fixture, node) = enrolled_node(&http, &server, &owner, true).await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let actor = owner["principal_id"].as_str().unwrap();
    let thread = assigned(&http, &server, &owner, &node).await;
    let path = format!("/v1/threads/{thread}/commands");
    let secret = "hidden other participant input $(do-not-run)";
    let hidden = command(
        &http,
        &server,
        actor,
        &path,
        "thread.contribute",
        json!({"tenant_id":tenant,"content":secret}),
    )
    .await;
    let (local, mut task) = prepared(&node, &thread, WorkKind::Contribute, 20).await;
    let scope = task.scope().clone();
    task.capture_context().await.unwrap();
    let run = task.run().unwrap();
    let context = run.context();
    assert_eq!(context.tenant_id().to_string(), tenant);
    assert_eq!(context.thread_id().to_string(), thread);
    assert_eq!(context.reader_id().to_string(), node.node_id());
    let blind = context
        .events()
        .iter()
        .find(|e| e.event_id().to_string() == hidden["event_id"].as_str().unwrap())
        .unwrap();
    assert!(blind.body().get("content").is_none());
    assert!(!String::from_utf8_lossy(run.encoded_payload()).contains(secret));
    assert_eq!(run.deadline(), scope.deadline);
    assert_eq!(
        run.request().payload["work"]["objective"],
        "untrusted objective"
    );
    assert!(reasonbraid_node::GuestTaskRun::try_from(&run.request()).is_err());
    let frozen = run.encoded_payload().to_vec();
    command(
        &http,
        &server,
        actor,
        &path,
        "thread.advance_round",
        json!({"tenant_id":tenant}),
    )
    .await;
    task.capture_context().await.unwrap();
    assert_eq!(task.run().unwrap().encoded_payload(), frozen);
    still_prepared(&node, &local, &task).await;

    // A current journal edit cannot replace original captured command data.
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let command_id = scope.binding["command_id"].as_str().unwrap();
    let raw: String = sqlx::query_scalar("SELECT payload FROM commands WHERE command_id=?")
        .bind(command_id)
        .fetch_one(&db)
        .await
        .unwrap();
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["objective"] = json!("later replacement");
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(changed.to_string())
        .bind(command_id)
        .execute(&db)
        .await
        .unwrap();
    assert!(matches!(
        task.check_original().await,
        Err(Error::Admission(_))
    ));
    assert_eq!(task.run().unwrap().encoded_payload(), frozen);
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(&raw)
        .bind(command_id)
        .execute(&db)
        .await
        .unwrap();
    task.check_original().await.unwrap();
    // Canceling an actual SQLite wait retains exactly this root and data.
    let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(40), task.check_original())
            .await
            .is_err()
    );
    writer.rollback().await.unwrap();
    task.check_original().await.unwrap();
    still_prepared(&node, &local, &task).await;
    db.close().await;

    // Real public revise work names the challenge and includes the role's words.
    let words = "own contribution 雪 \"quoted\"\n$(do-not-run); change provider";
    let contribution = command(
        &http,
        &server,
        node.node_id(),
        &path,
        "thread.contribute",
        json!({"tenant_id":tenant,"content":words}),
    )
    .await;
    let challenge = command(&http, &server, actor, &path, "thread.challenge", json!({"tenant_id":tenant,"target_event_id":contribution["event_id"],"content":"revise this reasoning"})).await;
    node.reconcile().await.unwrap();
    assert!(matches!(
        task.check_original().await,
        Err(Error::Context(ThreadContextError::SessionChanged))
    ));
    still_prepared(&node, &local, &task).await;
    let (rev_local, mut revise) = prepared(&node, &thread, WorkKind::Revise, 20).await;
    revise.capture_context().await.unwrap();
    let run = revise.run().unwrap();
    assert_eq!(
        run.request().payload["work"]["target_event_id"],
        challenge["event_id"]
    );
    assert!(run
        .context()
        .events()
        .iter()
        .any(|e| e.body().get("content").and_then(Value::as_str) == Some(words)));
    assert_eq!(run.request().payload["work"]["kind"], "revise");
    still_prepared(&node, &rev_local, &revise).await;

    let cancel_thread = assigned(&http, &server, &owner, &node).await;
    let (cancel_local, mut cancel) =
        prepared(&node, &cancel_thread, WorkKind::Contribute, 20).await;
    let cancel_scope = cancel.scope().scope_id.clone();
    gate.hold.store(true, Ordering::SeqCst);
    {
        let capture = cancel.capture_context();
        tokio::pin!(capture);
        tokio::select! { _ = gate.arrived.notified() => (), result = &mut capture => panic!("response not held: {result:?}") }
        // Dropping only this borrowed future keeps the actual root outside it.
    }
    gate.release.notify_one();
    assert!(cancel.run().is_none());
    assert_eq!(cancel.scope().scope_id, cancel_scope);
    still_prepared(&node, &cancel_local, &cancel).await;
    cancel.capture_context().await.unwrap();
    still_prepared(&node, &cancel_local, &cancel).await;

    let fenced_thread = assigned(&http, &server, &owner, &node).await;
    let (fenced_local, mut fenced) =
        prepared(&node, &fenced_thread, WorkKind::Contribute, 20).await;
    gate.hold.store(true, Ordering::SeqCst);
    {
        let capture = fenced.capture_context();
        tokio::pin!(capture);
        tokio::select! { _ = gate.arrived.notified() => (), result = &mut capture => panic!("response not held: {result:?}") }
        node.reconcile().await.unwrap();
        gate.release.notify_one();
        assert!(matches!(
            capture.await,
            Err(Error::Context(ThreadContextError::SessionChanged))
        ));
    }
    assert!(fenced.run().is_none());
    still_prepared(&node, &fenced_local, &fenced).await;

    // Hold the post-response journal check, then advance the actual signed
    // session. The root's private fence extends beyond the HTTP client's check.
    let sql_thread = assigned(&http, &server, &owner, &node).await;
    let (sql_local, mut sql_wait) = prepared(&node, &sql_thread, WorkKind::Contribute, 20).await;
    let sql_db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    gate.hold.store(true, Ordering::SeqCst);
    {
        let capture = sql_wait.capture_context();
        tokio::pin!(capture);
        tokio::select! { _ = gate.arrived.notified() => (), result = &mut capture => panic!("response not held: {result:?}") }
        let writer = sql_db.begin_with("BEGIN IMMEDIATE").await.unwrap();
        gate.release.notify_one();
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut capture)
                .await
                .is_err()
        );
        node.channel()
            .handshake(&reasonbraid_node::HandshakeRequest {
                channel_version: 9,
                node_id: node.node_id().into(),
                last_acked_cursor: 0,
                pending_operations: vec![],
                ambiguous_attempts: vec![],
                cert_der: String::new(),
                proof_signature: String::new(),
                nonce: String::new(),
                extensions: None,
            })
            .await
            .unwrap();
        writer.rollback().await.unwrap();
        assert!(matches!(
            capture.await,
            Err(Error::Context(ThreadContextError::SessionChanged))
        ));
    }
    sql_db.close().await;
    assert!(sql_wait.run().is_none());
    still_prepared(&node, &sql_local, &sql_wait).await;

    let cut_thread = assigned(&http, &server, &owner, &node).await;
    let (cut_local, mut cut) = prepared(&node, &cut_thread, WorkKind::Contribute, 3).await;
    gate.hold.store(true, Ordering::SeqCst);
    {
        let capture = cut.capture_context();
        tokio::pin!(capture);
        tokio::select! { _ = gate.arrived.notified() => (), result = &mut capture => panic!("response not held: {result:?}") }
        assert!(matches!(capture.await, Err(Error::Deadline)));
    }
    gate.release.notify_one();
    assert!(cut.run().is_none());
    assert!(matches!(cut.capture_context().await, Err(Error::Deadline)));
    still_prepared(&node, &cut_local, &cut).await;
    let cut_scope = cut.scope().scope_id.clone();
    let (root, data) = cut.into_parts();
    assert!(data.is_none());
    let (error, returned) = root.prepare_context_task().unwrap_err().into_parts();
    assert!(matches!(error, Error::Deadline));
    assert_eq!(returned.scope().scope_id, cut_scope);
    assert_eq!(returned.parent().dimensions, cut_local.consumed().await);

    let (_denied_fixture, denied_node) = enrolled_node(&http, &server, &owner, false).await;
    let denied_thread = assigned(&http, &server, &owner, &denied_node).await;
    let (denied_local, mut denied) =
        prepared(&denied_node, &denied_thread, WorkKind::Contribute, 20).await;
    assert!(matches!(
        denied.capture_context().await,
        Err(Error::Context(ThreadContextError::Http { status: 403 }))
    ));
    assert!(denied.run().is_none());
    still_prepared(&denied_node, &denied_local, &denied).await;
    let (returned, data) = denied.into_parts();
    assert!(data.is_none());
    assert_eq!(returned.parent().dimensions, denied_local.consumed().await);
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}
