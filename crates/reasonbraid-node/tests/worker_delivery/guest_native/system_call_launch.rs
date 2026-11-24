//! Actual system source owner survives canceled launch before/after child spawn.
use super::*;
use reasonbraid_node::{
    GuestSystemSerialEvent, GuestSystemSourceCallCustody, GuestSystemSourceCallPhase,
    HostGuestSystemCallPolicy,
};

struct LaunchWriter {
    locked: std::sync::mpsc::Receiver<()>,
    release: Option<std::sync::mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<Result<(), String>>>,
}
impl LaunchWriter {
    fn after_cache(path: std::path::PathBuf, work: std::path::PathBuf) -> Self {
        let (locked_tx, locked) = std::sync::mpsc::channel();
        let (release, release_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            runtime.block_on(async move {
                let db = sqlx::SqlitePool::connect_with(
                    sqlx::sqlite::SqliteConnectOptions::new().filename(path),
                )
                .await
                .map_err(|e| e.to_string())?;
                let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
                let result = async {
                    let cut = Instant::now() + Duration::from_secs(4);
                    loop {
                        let created =
                            std::fs::read_dir(&work)
                                .map_err(|e| e.to_string())?
                                .any(|entry| {
                                    entry.is_ok_and(|e| {
                                        e.file_name().to_string_lossy().starts_with("python-cache-")
                                    })
                                });
                        if created {
                            break;
                        }
                        if Instant::now() >= cut {
                            return Err("original source cache checkpoint not observed".into());
                        }
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                    // This directory is created only after the first launch
                    // admission check. Lock before the fixed child clock gate.
                    sqlx::query("BEGIN IMMEDIATE")
                        .execute(&mut *conn)
                        .await
                        .map_err(|e| e.to_string())?;
                    let signaled = locked_tx.send(()).map_err(|e| e.to_string());
                    let released = if signaled.is_ok() {
                        release_rx
                            .recv_timeout(Duration::from_secs(5))
                            .map_err(|e| e.to_string())
                    } else {
                        Ok(())
                    };
                    let rollback = sqlx::query("ROLLBACK")
                        .execute(&mut *conn)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string());
                    signaled.and(released).and(rollback)
                }
                .await;
                drop(conn);
                db.close().await;
                result
            })
        });
        Self {
            locked,
            release: Some(release),
            thread: Some(thread),
        }
    }
    fn release_and_join(&mut self) -> Result<(), String> {
        if let Some(release) = self.release.take() {
            let _ = release.send(());
        }
        match self.thread.take() {
            Some(thread) => thread
                .join()
                .map_err(|_| "original launch observer panicked".to_owned())?,
            None => Ok(()),
        }
    }
}
impl Drop for LaunchWriter {
    fn drop(&mut self) {
        let _ = self.release_and_join();
    }
}

#[tokio::test]
#[ignore = "actual original system source owner/Ready and canceled gates before/after spawn; explicit pinned Task artifacts required"]
async fn bound_native_system_call_launch_retains_actual_children_through_waits() {
    for case in ["ready", "edited-task", "cancel-before", "cancel-after"] {
        let stub = StubControlPlane::start().await;
        let task_input::TaskFixture {
            fixture,
            node,
            local,
            task,
            parent,
            maximum,
            raw,
        } = task_input::original_task(
            &stub,
            case,
            "Return the synthetic retained system launch response.".into(),
        )
        .await;
        let scope = task.scope().clone();
        let run = task.run().clone();
        let root = reasonbraid_core::repository_root().unwrap();
        host_process::native_inputs(&fixture, None);
        let key = fixture.join("secrets/api-key.json");
        let key_bytes = std::fs::read(&key).unwrap();
        let synthetic: Value = serde_json::from_slice(&key_bytes).unwrap();
        assert!(synthetic["value"]
            .as_str()
            .unwrap()
            .starts_with("synthetic-node-"));
        let profile = fixture.join("provider.json");
        let mut settings: Value =
            serde_json::from_slice(&std::fs::read(&profile).unwrap()).unwrap();
        settings["model"] = json!("reasonbraid-probe-model");
        settings["endpoint"] = json!("https://api.example.com/v1/responses");
        std::fs::write(&profile, serde_json::to_vec(&settings).unwrap()).unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let guest = native_config(&fixture, listener.local_addr().unwrap().port(), 18000);
        let worker = task
            .prepare_guest_control()
            .unwrap()
            .prepare_system_task_worker(guest.prepare_system_task_broker_sources().unwrap())
            .unwrap()
            .launch_system_task_broker(
                HostGuestSystemCallPolicy::new(&relative(&root, &profile), maximum, 5000).unwrap(),
                Instant::now() + Duration::from_secs(5),
            )
            .await
            .unwrap();
        worker.receive_ready().unwrap();
        worker.grant_execution().await.unwrap();
        let GuestSystemSerialEvent::Call(offer) = worker.receive_system_serial_event().unwrap()
        else {
            panic!("original system Call required")
        };
        let work = root.join(offer.work());
        let mut call = worker.prepare_system_source_call();
        assert_eq!(call.reserve().await, GuestSystemSourceCallPhase::InputReady);
        assert_eq!(
            call.prepare_checked().await,
            GuestSystemSourceCallPhase::Prepared
        );
        let call_id = match call.custody() {
            GuestSystemSourceCallCustody::Prepared(p) => p.hold().call_id.clone(),
            _ => panic!("actual original preparation required"),
        };
        let unpolled = call.launch_checked();
        drop(unpolled);
        assert_eq!(call.phase(), GuestSystemSourceCallPhase::Prepared);
        if case == "edited-task" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let mut changed: Value = serde_json::from_str(&raw).unwrap();
            changed["objective"] = json!("changed before retained system launch");
            sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                .bind(changed.to_string())
                .bind(scope.binding["command_id"].as_str().unwrap())
                .execute(&db)
                .await
                .unwrap();
            db.close().await;
        }
        if case == "cancel-before" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let mut lock = db.acquire().await.unwrap();
            sqlx::query("BEGIN IMMEDIATE")
                .execute(&mut *lock)
                .await
                .unwrap();
            {
                let launch = call.launch_checked();
                tokio::pin!(launch);
                std::future::poll_fn(|cx| match std::future::Future::poll(launch.as_mut(), cx) {
                    std::task::Poll::Pending => std::task::Poll::Ready(()),
                    std::task::Poll::Ready(phase) => {
                        panic!("locked pre-child launch completed: {phase:?}")
                    }
                })
                .await;
            }
            assert_eq!(call.phase(), GuestSystemSourceCallPhase::Launching);
            assert_eq!(
                call.launch_checked().await,
                GuestSystemSourceCallPhase::Launching
            );
            sqlx::query("ROLLBACK").execute(&mut *lock).await.unwrap();
            drop(lock);
            db.close().await;
        } else if case == "cancel-after" {
            assert!(!std::fs::read_dir(&work).unwrap().any(|entry| entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("python-cache-")));
            let mut writer = LaunchWriter::after_cache(node.journal().path().to_path_buf(), work);
            {
                let launch = call.launch_checked();
                tokio::pin!(launch);
                tokio::time::timeout(
                    Duration::from_secs(4),
                    std::future::poll_fn(|cx| {
                        let outcome = std::future::Future::poll(launch.as_mut(), cx);
                        if let std::task::Poll::Ready(phase) = outcome {
                            panic!("post-child gate completed before cancellation: {phase:?}");
                        }
                        match writer.locked.try_recv() {
                            Ok(()) => std::task::Poll::Ready(()),
                            Err(std::sync::mpsc::TryRecvError::Empty) => {
                                cx.waker().wake_by_ref();
                                std::task::Poll::Pending
                            }
                            Err(error) => panic!("original launch writer unavailable: {error}"),
                        }
                    }),
                )
                .await
                .expect("bounded actual post-child Pending witness");
            }
            assert_eq!(call.phase(), GuestSystemSourceCallPhase::Launching);
            assert_eq!(
                call.launch_checked().await,
                GuestSystemSourceCallPhase::Launching
            );
            writer.release_and_join().unwrap();
        } else {
            let phase = call.launch_checked().await;
            assert_eq!(
                phase,
                if case == "ready" {
                    GuestSystemSourceCallPhase::Running
                } else {
                    GuestSystemSourceCallPhase::LaunchFailed
                }
            );
            assert_eq!(call.launch_checked().await, phase);
            if case == "ready" {
                assert_eq!(call.receive_ready(), GuestSystemSourceCallPhase::Ready);
                assert_eq!(call.receive_ready(), GuestSystemSourceCallPhase::Ready);
                let ready = call.readiness().unwrap();
                assert_eq!(ready.call_id(), call_id);
                assert_eq!(ready.request_bytes(), offer.request_bytes());
            }
        }
        assert_eq!(call.finish(), GuestSystemSourceCallPhase::Stopped);
        assert_eq!(call.finish(), GuestSystemSourceCallPhase::Stopped);
        let pending = {
            let GuestSystemSourceCallCustody::Stopped { owner, prior } = call.into_custody() else {
                panic!("original stopped source required")
            };
            assert_eq!(owner.hold().call_id, call_id);
            assert_eq!(owner.hold().maximum, maximum);
            assert_eq!(
                owner.was_started(),
                matches!(case, "ready" | "cancel-after")
            );
            assert_eq!(owner.exit_status().is_some(), owner.was_started());
            assert_eq!(owner.readiness().is_some(), case == "ready");
            if case == "ready" {
                assert!(owner.exit_status().unwrap().success());
            }
            if case == "edited-task" {
                assert!(prior
                    .unwrap()
                    .to_string()
                    .contains("original task command payload changed"));
            } else {
                assert!(prior.is_none());
            }
            owner.into_input().into_pending().unwrap()
        };
        assert!(std::ptr::eq(pending.turn(), worker.turn()));
        drop(pending);
        let guest = worker.finish().unwrap();
        assert!(guest.was_started());
        assert!(guest.exit_status().is_some());
        assert_eq!(guest.task_run(), Some(&run));
        assert!(guest.task_answer().is_none());
        assert!(guest.execution_observation().is_none());
        let turn = guest.into_turn();
        assert_eq!(turn.scope().scope_id, scope.scope_id);
        assert_eq!(turn.scope().binding, scope.binding);
        assert_eq!(turn.scope().deadline, scope.deadline);
        assert_eq!(local.consumed().await, parent);
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap(),
            maximum
        );
        assert!(node
            .journal()
            .host_call_facts(&call_id)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(
            node.journal()
                .attempt_history(&scope.attempt_id)
                .await
                .unwrap()
                .len(),
            1
        );
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert_eq!(std::fs::read(&key).unwrap(), key_bytes);
        println!("retained source launch {case}: actual child/inputs held through Pending or Ready and joined, same root/hold/cut, no Dispatch/fact/event/terminal");
    }
}
