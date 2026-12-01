//! Actual context ownership stays outside canceled Worker observations.
use super::system_work::{config, db, local, no_terminal, operation};
use super::*;
use axum::extract::Request;
use reasonbraid_node::{GuestSystemTaskAdapter, GuestTaskWorkPhase, Worker, WorkerError};
use std::sync::{mpsc, Arc};

#[derive(Default)]
struct PollGate {
    hold: AtomicBool,
    arrived: tokio::sync::Notify,
    release: tokio::sync::Notify,
    released: AtomicBool,
    exited: tokio::sync::Notify,
}

struct HeldPoll<'a>(&'a PollGate);

impl Drop for HeldPoll<'_> {
    fn drop(&mut self) {
        self.0.exited.notify_one();
    }
}

async fn hold_poll(State(gate): State<Arc<PollGate>>, request: Request, next: Next) -> Response {
    let poll = request.uri().path().ends_with("/poll");
    let response = next.run(request).await;
    if poll && gate.hold.swap(false, Ordering::SeqCst) {
        // The disconnected client can drop this future while it is held.
        let _held = HeldPoll(&gate);
        gate.arrived.notify_one();
        gate.release.notified().await;
        gate.released.store(true, Ordering::SeqCst);
    }
    response
}

// Declared after the Worker. Unwind releases its physical HTTP barriers before
// the Worker stops/joins the original capture; fresh gates belong to each case.
struct ReleaseGates(Arc<Gate>, Arc<PollGate>);
impl ReleaseGates {
    fn release(&self) {
        self.0.hold.store(false, Ordering::SeqCst);
        self.1.hold.store(false, Ordering::SeqCst);
        self.0.release.notify_one();
        self.1.release.notify_one();
    }
}
impl Drop for ReleaseGates {
    fn drop(&mut self) {
        self.release();
    }
}

// This independent owner acquires the writer before work starts. Its guard is
// declared after the Worker, so an assertion/panic cannot strand the admission
// join behind a writer owned by the unwinding test. No native join is detached.
struct WriterHold {
    release: Option<mpsc::Sender<Duration>>,
    thread: Option<std::thread::JoinHandle<Result<(), String>>>,
    released: Arc<AtomicBool>,
}
impl WriterHold {
    fn new(path: &std::path::Path) -> Self {
        let path = path.to_owned();
        let (locked, ready) = mpsc::sync_channel(1);
        let (release, wait) = mpsc::channel::<Duration>();
        let released = Arc::new(AtomicBool::new(false));
        let observed = released.clone();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| error.to_string())?;
            runtime.block_on(async {
                let database = sqlx::SqlitePool::connect_with(
                    sqlx::sqlite::SqliteConnectOptions::new().filename(path),
                )
                .await
                .map_err(|error| error.to_string())?;
                let writer = database
                    .begin_with("BEGIN IMMEDIATE")
                    .await
                    .map_err(|error| error.to_string())?;
                let delay = if locked.send(()).is_ok() {
                    wait.recv_timeout(Duration::from_secs(8))
                        .unwrap_or_default()
                } else {
                    Duration::ZERO
                };
                std::thread::sleep(delay);
                let result = writer.rollback().await.map_err(|error| error.to_string());
                database.close().await;
                observed.store(result.is_ok(), Ordering::SeqCst);
                result
            })
        });
        let held = Self {
            release: Some(release),
            thread: Some(thread),
            released,
        };
        if let Err(error) = ready.recv_timeout(Duration::from_secs(3)) {
            let stopped = held.finish();
            panic!("original writer readiness failed: {error}; joined: {stopped:?}");
        }
        held
    }
    fn release_after(&mut self, delay: Duration) -> Result<(), mpsc::SendError<Duration>> {
        self.release
            .take()
            .map_or(Ok(()), |sender| sender.send(delay))
    }
    fn finish(mut self) -> std::thread::Result<Result<(), String>> {
        let _ = self.release_after(Duration::ZERO);
        self.thread
            .take()
            .expect("original writer join retained")
            .join()
    }
}
impl Drop for WriterHold {
    fn drop(&mut self) {
        let _ = self.release_after(Duration::ZERO);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[tokio::test]
async fn explicit_system_context_worker_retains_capture_poll_refusals_and_owning_drop() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL fixture required");
    for case in ["capture", "no-inspect", "local-denial", "sql-drop"] {
        let capture = Arc::new(Gate::default());
        let poll = Arc::new(PollGate::default());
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
            json!({"kind":"human","name":format!("system-context-worker-{case}")}),
        )
        .await;
        let (fixture, node) = enrolled_node(&http, &server, &owner, case != "no-inspect").await;
        let thread = assigned(&http, &server, &owner, &node).await;
        let operation = operation(&node, &thread).await;
        let item = node
            .journal()
            .work_items()
            .await
            .unwrap()
            .into_iter()
            .find(|item| item.operation_id.as_deref() == Some(operation.as_str()))
            .unwrap();
        let settings = config(&fixture);
        let limits = settings.limits();
        let unbounded = Worker::<GuestSystemTaskAdapter>::new_guest_system_context_task(
            node.clone(),
            settings.clone(),
            Arc::new(LocalBudget::new(BudgetDimensions::default())),
            Duration::from_millis(10),
        );
        assert!(
            matches!(unbounded, Err(error) if error.kind() == std::io::ErrorKind::InvalidInput)
        );
        let local = if case == "local-denial" {
            Arc::new(LocalBudget::new(BudgetDimensions {
                calls: Some(0),
                input_tokens: Some(0),
                output_tokens: Some(0),
                wall_clock_seconds: Some(0),
            }))
        } else {
            local()
        };
        let empty = local.consumed().await;
        let worker = Worker::<GuestSystemTaskAdapter>::new_guest_system_context_task(
            node.clone(),
            settings,
            local.clone(),
            Duration::from_millis(10),
        )
        .unwrap();
        let mut writer = (case == "sql-drop").then(|| WriterHold::new(node.journal().path()));
        let release = ReleaseGates(capture.clone(), poll.clone());
        if case == "capture" {
            capture.hold.store(true, Ordering::SeqCst);
        }
        let mut start_error = worker.process(&item).await.err();
        let database = db(&node).await;
        let mut held_snapshot = None;
        let mut sql_snapshot = None;
        let mut refusal = None;
        if case == "sql-drop" {
            let preparing = tokio::time::timeout(Duration::from_secs(2), async {
                while worker.guest_system_task_phase(&operation)
                    != Some(GuestTaskWorkPhase::Preparing)
                {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await;
            let before: Result<i64, _> = sqlx::query_scalar("SELECT COUNT(*) FROM attempts")
                .fetch_one(&database)
                .await;
            let held = writer.as_mut().expect("original writer guard");
            let locked = !held.released.load(Ordering::SeqCst);
            let sent = held.release_after(Duration::from_millis(50));
            drop(worker); // Actual current-thread stop/join waits for original admission.
            let released = held.released.load(Ordering::SeqCst);
            let joined = writer.take().unwrap().finish();
            sql_snapshot = Some((preparing, before, locked, sent, released, joined));
        } else {
            if case == "capture" {
                let arrived =
                    tokio::time::timeout(Duration::from_secs(8), capture.arrived.notified()).await;
                poll.hold.store(true, Ordering::SeqCst);
                let poll_arrived = {
                    let tick = worker.tick();
                    tokio::pin!(tick);
                    tokio::time::timeout(Duration::from_secs(3), async {
                        tokio::select! { ()=poll.arrived.notified()=>true, _=&mut tick=>false }
                    })
                    .await
                }; // Cancel only the actual held tick/HTTP observation.
                let phase = worker.guest_system_task_phase(&operation);
                let recovery = worker.guest_system_task_recovery_pending(&operation);
                let repeated = worker.process(&item).await;
                let attempts = node.journal().attempts_for_operation(&operation).await;
                let charge = local.consumed().await;
                release.release();
                let handler_exit =
                    tokio::time::timeout(Duration::from_secs(2), poll.exited.notified()).await;
                held_snapshot = Some((
                    arrived,
                    poll_arrived,
                    phase,
                    recovery,
                    repeated,
                    attempts,
                    charge,
                    handler_exit,
                ));
            }
            let first = if let Some(error) = start_error.take() {
                Ok(error)
            } else {
                tokio::time::timeout(Duration::from_secs(10), async {
                    loop {
                        match worker.process(&item).await {
                            Err(error) => break error,
                            Ok(()) => tokio::time::sleep(Duration::from_millis(5)).await,
                        }
                    }
                })
                .await
            };
            let repeated = worker.process(&item).await;
            let tick = tokio::time::timeout(Duration::from_secs(2), worker.tick()).await;
            let phase = worker.guest_system_task_phase(&operation);
            let recovery = worker.guest_system_task_recovery_pending(&operation);
            release.release();
            drop(worker); // Actual owning joins before every captured assertion.
            refusal = Some((first, repeated, tick, phase, recovery));
        }
        assert!(
            start_error.is_none(),
            "original SQL admission did not schedule: {start_error:?}"
        );
        if let Some((preparing, before, locked, sent, released, joined)) = sql_snapshot {
            preparing.unwrap();
            assert_eq!(before.unwrap(), 0);
            assert!(locked && released);
            sent.unwrap();
            joined.unwrap().unwrap();
        }
        if let Some((arrived, polled, phase, recovery, repeated, attempts, charge, handler_exit)) =
            held_snapshot
        {
            arrived.unwrap();
            assert!(polled.unwrap());
            repeated.unwrap();
            handler_exit.expect("held poll middleware exits on release or client cancellation");
            eprintln!(
                "held poll middleware exited; observed release: {}",
                poll.released.load(Ordering::SeqCst)
            );
            assert_eq!(phase, Some(GuestTaskWorkPhase::Preparing));
            assert_eq!(recovery, Some(false));
            let attempts = attempts.unwrap();
            assert_eq!(attempts.len(), 1);
            assert_eq!(attempts[0].status, "prepared");
            assert_eq!(
                charge,
                BudgetDimensions {
                    calls: Some(1),
                    input_tokens: Some(2000),
                    output_tokens: Some(2000),
                    wall_clock_seconds: Some(120)
                }
            );
        }
        if let Some((first, repeated, tick, phase, recovery)) = refusal {
            let error = first.unwrap();
            assert!(matches!(error, WorkerError::GuestTask(_)), "{error}");
            let first = error.to_string();
            assert_eq!(repeated.unwrap_err().to_string(), first);
            assert_eq!(tick.unwrap().unwrap_err().to_string(), first);
            assert_eq!(phase, Some(GuestTaskWorkPhase::Returned));
            assert_eq!(recovery, Some(false));
            assert!(first.chars().count() <= 1100 && !first.contains('\0'));
            assert!(
                first.contains(match case {
                    "capture" => "original system task completion unverified",
                    "no-inspect" => "original context task read refused",
                    "local-denial" => "local headroom does not cover original host parent",
                    _ => unreachable!(),
                }),
                "{first}"
            );
        }
        let attempts = node
            .journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap();
        if case == "local-denial" {
            assert!(attempts.is_empty());
            assert_eq!(local.consumed().await, empty);
        } else {
            assert_eq!(attempts.len(), 1);
            assert_eq!(
                attempts[0].status,
                if case == "capture" {
                    "outcome_unknown"
                } else {
                    "prepared"
                }
            );
            let history = node
                .journal()
                .attempt_history(&attempts[0].attempt_id)
                .await
                .unwrap();
            if case == "capture" {
                assert_eq!(history.len(), 2);
                assert_eq!(history[0].from_status, "prepared");
                assert_eq!(history[0].to_status, "dispatched");
                assert_eq!(history[1].from_status, "dispatched");
                assert_eq!(history[1].to_status, "outcome_unknown");
            } else {
                assert!(history.is_empty());
            }
            let scope: String = sqlx::query_scalar("SELECT scope_id FROM host_budget_scopes")
                .fetch_one(&database)
                .await
                .unwrap();
            let original = node.journal().host_budget_scope(&scope).await.unwrap();
            assert_eq!(original.binding["operation_id"], operation);
            assert_eq!(original.limits, limits);
            no_terminal(&node, &operation, &local).await;
        }
        let calls: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_call_holds")
            .fetch_one(&database)
            .await
            .unwrap();
        let facts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts")
            .fetch_one(&database)
            .await
            .unwrap();
        let terminals: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_turn_finalizations")
            .fetch_one(&database)
            .await
            .unwrap();
        assert_eq!((calls, facts, terminals), (0, 0, 0));
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(!fixture.join("never-created").exists());
        database.close().await;
        println!("original system context Worker {case}: original custody/first cause/holds/joins retained; no VM/provider/report/terminal");
    }
}
