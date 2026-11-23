//! Actual public Node/Worker selection, canceled poll and retained refusal.
use super::*;
use reasonbraid_node::{
    GuestContextTaskWorkerConfig, GuestTaskAdapter, GuestTaskWorkPhase, Worker, WorkerError,
};

fn config(fixture: &Fixture) -> GuestContextTaskWorkerConfig {
    let root = reasonbraid_core::repository_root().unwrap();
    let missing = fixture.join("never-created");
    let name = missing.strip_prefix(root).unwrap().to_str().unwrap();
    GuestContextTaskWorkerConfig::parse(&serde_json::to_vec(&json!({
        "version":2,
        "turn":{"lifetime_ms":25000,"limits":{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":30,"request_bytes":131072,"response_bytes":131072}},
        "guest":{"runtime_profile":format!("{name}/runtime.json"),"artifacts":format!("{name}/artifacts"),"host_control_port":4312,"lifetime_ms":18000},
        "call":{"provider_profile":format!("{name}/provider.json"),"fixture_port":4313,"lifetime_ms":5000,"limits":{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":5,"request_bytes":131072,"response_bytes":131072}},
        "certificate":format!("{name}/ca.pem")
    })).unwrap()).unwrap()
}

async fn hold_poll(
    State(gate): State<Arc<Gate>>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let selected = request.uri().path() == "/v1/nodes/poll";
    let response = next.run(request).await;
    if selected && response.status() == 200 && gate.hold.swap(false, Ordering::SeqCst) {
        gate.arrived.notify_one();
        gate.release.notified().await;
    }
    response
}

#[tokio::test]
async fn explicit_context_worker_retains_original_capture_across_canceled_tick_and_refusal() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL fixture required");
    let capture = Arc::new(Gate::default());
    let poll = Arc::new(Gate::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = api_router(pool.clone())
        .merge(node_router(
            pool.clone(),
            Arc::new(ensure_server_ca(&pool).await.unwrap()),
        ))
        .layer(middleware::from_fn_with_state(capture.clone(), observe))
        .layer(middleware::from_fn_with_state(poll.clone(), hold_poll));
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
        json!({"kind":"human","name":"context-worker-owner"}),
    )
    .await;
    for inspect in [true, false] {
        let (fixture, node) = enrolled_node(&http, &server, &owner, inspect).await;
        let thread = assigned(&http, &server, &owner, &node).await;
        let item = node
            .journal()
            .work_items()
            .await
            .unwrap()
            .into_iter()
            .find(|item| item.thread_id == thread)
            .unwrap();
        let operation = item.operation_id.as_deref().unwrap();
        let local = Arc::new(LocalBudget::new(BudgetDimensions {
            calls: Some(10),
            input_tokens: Some(10000),
            output_tokens: Some(10000),
            wall_clock_seconds: Some(600),
        }));
        let worker = Worker::<GuestTaskAdapter>::new_guest_context_task(
            node.clone(),
            config(&fixture),
            local.clone(),
            Duration::from_millis(10),
        )
        .unwrap();
        if inspect {
            capture.hold.store(true, Ordering::SeqCst);
        }
        let started = worker.process(&item).await;
        if inspect {
            let arrived =
                tokio::time::timeout(Duration::from_secs(8), capture.arrived.notified()).await;
            poll.hold.store(true, Ordering::SeqCst);
            // The original context job is already registered outside this actual
            // tick/HTTP future. Cancel only the held channel observation.
            let poll_arrived = {
                let tick = worker.tick();
                tokio::pin!(tick);
                tokio::select! {
                    result=tokio::time::timeout(Duration::from_secs(3),poll.arrived.notified())=>result.is_ok(),
                    _=&mut tick=>false,
                }
            };
            let phase = worker.guest_task_phase(operation);
            poll.release.notify_one();
            capture.release.notify_one();
            assert!(started.is_ok() && arrived.is_ok() && poll_arrived);
            assert_eq!(phase, Some(GuestTaskWorkPhase::Preparing));
        }
        let error = if let Err(error) = started {
            error
        } else {
            tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    match worker.process(&item).await {
                        Err(error) => break error,
                        Ok(()) => tokio::time::sleep(Duration::from_millis(10)).await,
                    }
                }
            })
            .await
            .unwrap()
        };
        assert!(matches!(error, WorkerError::GuestTask(_)), "{error}");
        let first = error.to_string();
        assert!(first.len() < 2048);
        assert_eq!(
            worker.guest_task_phase(operation),
            Some(GuestTaskWorkPhase::Returned)
        );
        assert_eq!(worker.process(&item).await.unwrap_err().to_string(), first);
        assert_eq!(worker.tick().await.unwrap_err().to_string(), first);
        let attempts = node
            .journal()
            .attempts_for_operation(operation)
            .await
            .unwrap();
        assert_eq!(attempts.len(), 1);
        let history = node
            .journal()
            .attempt_history(&attempts[0].attempt_id)
            .await
            .unwrap();
        if inspect {
            assert!(
                first.contains("original task completion unverified"),
                "{first}"
            );
            assert_eq!(attempts[0].status, "outcome_unknown");
            assert_eq!(history.len(), 2);
            assert_eq!(history[0].to_status, "dispatched");
            assert_eq!(history[1].to_status, "outcome_unknown");
        } else {
            assert!(
                first.contains("original context task read refused"),
                "{first}"
            );
            assert_eq!(attempts[0].status, "prepared");
            assert!(history.is_empty());
        }
        assert_eq!(
            local.consumed().await,
            BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(2000),
                output_tokens: Some(2000),
                wall_clock_seconds: Some(120)
            }
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(!fixture.join("never-created").exists());
        drop(worker);
        assert_eq!(
            node.journal()
                .attempts_for_operation(operation)
                .await
                .unwrap()
                .len(),
            1
        );
    }
}
