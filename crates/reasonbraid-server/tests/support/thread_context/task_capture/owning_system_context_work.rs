//! Actual original owning scope through admission, capture and joined refusal.
use super::*;
use reasonbraid_node::{
    GuestSystemContextTaskWorkCustody as Custody, GuestSystemContextTaskWorkExecution as Execution,
    GuestSystemContextTaskWorkerConfig, GuestSystemTaskFinishError, GuestSystemTaskWorkCustody,
    GuestTaskRun, GuestTaskWorkError, GuestTaskWorkPhase,
};

pub(super) fn config(fixture: &Fixture) -> GuestSystemContextTaskWorkerConfig {
    let root = reasonbraid_core::repository_root().unwrap();
    let missing = fixture.join("never-created");
    let relative = missing.strip_prefix(root).unwrap().to_str().unwrap();
    GuestSystemContextTaskWorkerConfig::parse(&serde_json::to_vec(&json!({
        "version":4,
        "turn":{"lifetime_ms":25000,"limits":{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":30,"request_bytes":131072,"response_bytes":131072}},
        "guest":{"runtime_profile":format!("{relative}/runtime.json"),"artifacts":format!("{relative}/artifacts"),"host_control_port":4312,"lifetime_ms":18000},
        "call":{"provider_profile":format!("{relative}/provider.json"),"lifetime_ms":5000,"limits":{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":5,"request_bytes":131072,"response_bytes":131072}}
    })).unwrap()).unwrap()
}

pub(super) async fn operation(node: &Node, thread: &str) -> String {
    node.journal()
        .work_items()
        .await
        .unwrap()
        .into_iter()
        .find(|item| {
            item.thread_id == thread
                && serde_json::from_str::<reasonbraid_core::WorkItem>(&item.payload)
                    .unwrap()
                    .kind
                    == WorkKind::Contribute
        })
        .unwrap()
        .operation_id
        .unwrap()
}
pub(super) fn local() -> Arc<LocalBudget> {
    Arc::new(LocalBudget::new(BudgetDimensions {
        calls: Some(10),
        input_tokens: Some(10000),
        output_tokens: Some(10000),
        wall_clock_seconds: Some(600),
    }))
}
pub(super) async fn db(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}
async fn joined(execution: Execution) -> reasonbraid_node::GuestSystemContextTaskWorkResult {
    tokio::task::spawn_blocking(move || execution.into_result())
        .await
        .unwrap()
        .unwrap()
}
pub(super) async fn no_terminal(node: &Node, operation: &str, local: &LocalBudget) {
    let attempts = node
        .journal()
        .attempts_for_operation(operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    let database = db(node).await;
    let finalizations: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_turn_finalizations")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(finalizations, 0);
    let calls: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_call_holds")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(calls, 0);
    database.close().await;
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(
        local.consumed().await,
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(2000),
            output_tokens: Some(2000),
            wall_clock_seconds: Some(120)
        }
    );
}

#[tokio::test]
async fn original_system_context_work_keeps_original_capture_fences_and_preparation_custody() {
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
        json!({"kind":"human","name":"original-system-context-work-owner"}),
    )
    .await;

    // Queued stop joins the original thread without entering any admission.
    let (fixture, node) = enrolled_node(&http, &server, &owner, true).await;
    let thread = assigned(&http, &server, &owner, &node).await;
    let operation = operation(&node, &thread).await;
    let local = local();
    let empty = local.consumed().await;
    let execution = Execution::spawn(
        node.clone(),
        &operation,
        (Utc::now() + chrono::Duration::seconds(25)).into(),
        config(&fixture),
        local.clone(),
    )
    .unwrap();
    let control = execution.control().unwrap();
    assert_eq!(control.phase(), GuestTaskWorkPhase::Queued);
    assert!(!execution.body_finished());
    control.request_stop();
    let result = joined(execution).await;
    assert!(matches!(result.custody(), Custody::Unprepared));
    assert!(result.run().is_none());
    assert!(result.errors().is_empty());
    assert!(node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(local.consumed().await, empty);

    // Stop cannot cancel original SQL admission or infer unused work from it.
    let database = db(&node).await;
    let writer = database.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let deadline = Utc::now() + chrono::Duration::seconds(25);
    let execution = Execution::spawn(
        node.clone(),
        &operation,
        deadline.into(),
        config(&fixture),
        local.clone(),
    )
    .unwrap();
    let control = execution.control().unwrap();
    let started = control.start();
    let repeated = control.start();
    let preparing = tokio::time::timeout(Duration::from_secs(2), async {
        while control.phase() != GuestTaskWorkPhase::Preparing {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let waiting = !execution.body_finished();
    let candidates: Result<i64, _> =
        sqlx::query_scalar("SELECT COUNT(*) FROM attempts WHERE operation_id=?")
            .bind(&operation)
            .fetch_one(&database)
            .await;
    control.request_stop();
    let rolled = writer.rollback().await;
    let result = joined(execution).await;
    started.unwrap();
    assert!(repeated.is_err());
    rolled.unwrap();
    assert!(preparing.is_ok() && waiting);
    assert_eq!(candidates.unwrap(), 0);
    assert!(result.errors().is_empty(), "{result:?}");
    assert!(result.run().is_none());
    let Custody::Prepared(prepared) = result.custody() else {
        panic!("actual prepared owner retained: {result:?}")
    };
    assert_eq!(prepared.scope().binding["operation_id"], operation);
    assert_eq!(prepared.scope().deadline, deadline);
    assert!(node
        .journal()
        .attempt_history(&prepared.scope().attempt_id)
        .await
        .unwrap()
        .is_empty());
    no_terminal(&node, &operation, &local).await;
    database.close().await;

    // Observation cancellation cannot cancel the fixed capture. Stop after a
    // real response preserves either the exact captured owner or first fence.
    for fenced in [false, true] {
        let (fixture, node) = enrolled_node(&http, &server, &owner, true).await;
        let thread = assigned(&http, &server, &owner, &node).await;
        let operation = self::operation(&node, &thread).await;
        let local = self::local();
        gate.hold.store(true, Ordering::SeqCst);
        let execution = Execution::spawn(
            node.clone(),
            &operation,
            (Utc::now() + chrono::Duration::seconds(25)).into(),
            config(&fixture),
            local.clone(),
        )
        .unwrap();
        let control = execution.control().unwrap();
        control.start().unwrap();
        let arrived = tokio::time::timeout(Duration::from_secs(8), gate.arrived.notified()).await;
        // Drop only a scheduling observation while this actual owner is held.
        let observed = tokio::time::timeout(Duration::from_millis(30), async {
            while !execution.body_finished() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await;
        let handshake = if fenced {
            Some(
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
                    .await,
            )
        } else {
            None
        };
        control.request_stop();
        gate.release.notify_one();
        let result = joined(execution).await;
        assert!(
            arrived.is_ok() && observed.is_err(),
            "actual response was held: {result:?}"
        );
        if let Some(handshake) = handshake {
            handshake.unwrap();
        }
        let Custody::Context(context) = result.custody() else {
            panic!("actual context owner retained: {result:?}")
        };
        still_prepared(&node, &local, context).await;
        assert_eq!(context.scope().binding["operation_id"], operation);
        if fenced {
            assert!(result.run().is_none() && context.run().is_none());
            assert!(
                matches!(result.errors(),[GuestTaskWorkError::Io(error)] if matches!(error.get_ref().and_then(|error| error.downcast_ref::<Error>()),Some(Error::Context(ThreadContextError::SessionChanged))))
            );
        } else {
            assert!(result.errors().is_empty(), "{result:?}");
            let run = result.run().unwrap();
            assert_eq!(
                run.encoded_payload(),
                context.run().unwrap().encoded_payload()
            );
            assert_eq!(
                run.deadline(),
                reasonbraid_core::UtcTimestamp::from(context.scope().deadline)
            );
            assert!(GuestTaskRun::try_from(&run.request()).is_err());
        }
        no_terminal(&node, &operation, &local).await;
    }

    // Public service refusal retains the actual captured-root owner without
    // inspection authority; settings4 or copied context DATA cannot grant it.
    let (fixture, node) = enrolled_node(&http, &server, &owner, false).await;
    let thread = assigned(&http, &server, &owner, &node).await;
    let operation = self::operation(&node, &thread).await;
    let local = self::local();
    let execution = Execution::spawn(
        node.clone(),
        &operation,
        (Utc::now() + chrono::Duration::seconds(25)).into(),
        config(&fixture),
        local.clone(),
    )
    .unwrap();
    execution.control().unwrap().start().unwrap();
    let result = joined(execution).await;
    let Custody::Context(context) = result.custody() else {
        panic!("actual refused context preparation retained")
    };
    assert!(result.run().is_none() && context.run().is_none());
    assert!(matches!(result.errors(), [GuestTaskWorkError::Io(error)]
        if matches!(error.get_ref().and_then(|error| error.downcast_ref::<Error>()), Some(Error::Context(_)))));
    still_prepared(&node, &local, context).await;
    no_terminal(&node, &operation, &local).await;

    // Runtime/provider paths are DATA for the fixed isolated child. Its first
    // profile open fails before Ready, after original context Dispatch. The
    // actual join retains the first Ready IO and recorded original uncertainty;
    // no execution/source grant, VM/provider request, terminal or refund is made.
    let (fixture, node) = enrolled_node(&http, &server, &owner, true).await;
    let thread = assigned(&http, &server, &owner, &node).await;
    let operation = self::operation(&node, &thread).await;
    let local = self::local();
    let execution = Execution::spawn(
        node.clone(),
        &operation,
        (Utc::now() + chrono::Duration::seconds(25)).into(),
        config(&fixture),
        local.clone(),
    )
    .unwrap();
    execution.control().unwrap().start().unwrap();
    let result = joined(execution).await;
    let run = result.run().unwrap();
    assert_eq!(run.request().payload["version"], 2);
    assert!(result.errors().is_empty(), "{result:?}");
    let Custody::Work(GuestSystemTaskWorkCustody::Completion(error)) = result.custody() else {
        panic!("actual joined refusal retained: {result:?}")
    };
    let GuestSystemTaskFinishError::Unverified(serial) = error.as_ref() else {
        panic!("no private completion proof: {error:?}")
    };
    assert_eq!(serial.run(), run);
    assert_eq!(serial.known_sources(), 0);
    assert!(serial.answer().is_none());
    assert!(
        matches!(
            serial.errors(),
            [reasonbraid_node::GuestSystemTaskSerialError::Io(_)]
        ),
        "original Ready IO retained: {:?}",
        serial.errors()
    );
    let reasonbraid_node::GuestSystemTaskSerialCustody::Uncertain(uncertain) = serial.custody()
    else {
        panic!("actual joined original uncertainty retained: {serial:?}")
    };
    assert!(uncertain.recorded());
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "outcome_unknown");
    let history = node
        .journal()
        .attempt_history(&attempts[0].attempt_id)
        .await
        .unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].from_status, "prepared");
    assert_eq!(history[0].to_status, "dispatched");
    assert_eq!(history[1].from_status, "dispatched");
    assert_eq!(history[1].to_status, "outcome_unknown");
    no_terminal(&node, &operation, &local).await;
    assert!(!fixture.join("never-created").exists());
    println!("original system context Work: queued/SQL stop/held capture/fence/inspection refusal and actual SDK preparation/join preserve original custody; no VM/provider/report/terminal");
}
