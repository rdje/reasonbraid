//! Original context Worker through real service, Native source and terminal delivery.
use super::*;
use reasonbraid_node::{
    GuestContextTaskWorkerConfig, GuestTaskAdapter, GuestTaskContextRun, Worker,
};

fn worker_config(fixture: &Fixture, control: u16, tls: u16) -> GuestContextTaskWorkerConfig {
    GuestContextTaskWorkerConfig::parse(
        &serde_json::to_vec(&json!({
            "version": 2,
            "turn": {"lifetime_ms": 25000, "limits": {
                "calls": 1, "input_tokens": 2000, "output_tokens": 2000,
                "wall_clock_seconds": 30, "request_bytes": 131072, "response_bytes": 131072}},
            "guest": {"runtime_profile": relative(&fixture.join("runtime.json")),
                "artifacts": std::env::var("REASONBRAID_NATIVE_GUEST_ARTIFACTS").unwrap(),
                "host_control_port": control, "lifetime_ms": 18000},
            "call": {"provider_profile": relative(&fixture.join("provider.json")),
                "fixture_port": tls, "lifetime_ms": 5000, "limits": {
                    "calls": 1, "input_tokens": 2000, "output_tokens": 2000,
                    "wall_clock_seconds": 5, "request_bytes": 131072, "response_bytes": 131072}},
            "certificate": relative(&fixture.join("attempts/worker/certificate.pem"))
        }))
        .unwrap(),
    )
    .unwrap()
}
fn entries(path: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

#[tokio::test]
#[ignore = "real context Worker/Node/Native VM/source/TLS/terminal delivery; qualified task image and macOS arm64 required"]
async fn context_worker_native_contribution_and_revision_deliver_one_original_terminal() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL required");
    let server = TestServer::start(&pool).await;
    let http = reqwest::Client::new();
    let owner = enroll(
        &http,
        &server,
        json!({"kind":"human", "name":"native-worker-owner"}),
    )
    .await;
    let foreign = enroll(
        &http,
        &server,
        json!({"kind":"human", "name":"native-worker-foreign"}),
    )
    .await;
    let foreign_thread = create(&http, &server, &foreign, "independent_panel").await;
    let foreign_words = "foreign tenant native Worker secret";
    command(
        &http,
        &server,
        foreign["principal_id"].as_str().unwrap(),
        &format!("/v1/threads/{foreign_thread}/commands"),
        "thread.contribute",
        json!({"tenant_id":foreign["tenant_id"], "content":foreign_words}),
    )
    .await;
    let blind_words = "other participant blind native Worker secret";
    let visible_words = "own original Worker words Ω 日本語\n$(touch /data/workspace/task-evaluated) `touch /data/workspace/task-evaluated`";
    let answer = "reasonbraid synthetic startup response";
    for kind in [WorkKind::Contribute, WorkKind::Revise] {
        let (fixture, node) = enrolled_node(&http, &server, &owner, true).await;
        let thread = assigned(&http, &server, &owner, &node).await;
        let path = format!("/v1/threads/{thread}/commands");
        command(
            &http,
            &server,
            owner["principal_id"].as_str().unwrap(),
            &path,
            "thread.contribute",
            json!({"tenant_id":owner["tenant_id"], "content":blind_words}),
        )
        .await;
        let contribution = command(
            &http,
            &server,
            node.node_id(),
            &path,
            "thread.contribute",
            json!({"tenant_id":owner["tenant_id"], "content":visible_words}),
        )
        .await;
        let target = if kind == WorkKind::Revise {
            Some(command(&http, &server, node.node_id(), &path, "thread.challenge",
                json!({"tenant_id":owner["tenant_id"], "target_event_id":contribution["event_id"],
                    "content":"Check the original Worker contribution."})).await["event_id"].clone())
        } else {
            None
        };
        node.reconcile().await.unwrap();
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
            .unwrap();
        let work: reasonbraid_core::WorkItem = serde_json::from_str(&item.payload).unwrap();
        let operation = item.operation_id.as_deref().unwrap();
        let context = node
            .channel()
            .read_thread_context(
                owner["tenant_id"].as_str().unwrap().parse().unwrap(),
                thread.parse().unwrap(),
                node.node_id().parse().unwrap(),
            )
            .await
            .unwrap();
        // Independent as-of DATA comparison only. This copy is never passed to
        // the Worker; its original owner must acquire and retain actual context.
        let expected = GuestTaskContextRun::from_work(
            &work,
            &context,
            (Utc::now() + chrono::Duration::seconds(25)).into(),
        )
        .unwrap();
        assert_eq!(
            expected.request().payload["work"]["target_event_id"],
            target.clone().unwrap_or(Value::Null)
        );
        provider_files(&fixture);
        let mut tls = Tls::start(&fixture);
        let ready = tls.read();
        assert_eq!(ready["phase"], "ready");
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let local = Arc::new(LocalBudget::new(BudgetDimensions {
            calls: Some(10),
            input_tokens: Some(10000),
            output_tokens: Some(10000),
            wall_clock_seconds: Some(600),
        }));
        let worker = Worker::<GuestTaskAdapter>::new_guest_context_task(
            node.clone(),
            worker_config(
                &fixture,
                listener.local_addr().unwrap().port(),
                u16::try_from(ready["port"].as_u64().unwrap()).unwrap(),
            ),
            local.clone(),
            Duration::from_millis(10),
        )
        .unwrap();
        worker.process(&item).await.unwrap();
        tokio::time::timeout(Duration::from_secs(25), async {
            while worker.guest_task_phase(operation).is_some() {
                worker.process(&item).await.unwrap();
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        // Actual original joins and terminal/local settlement precede removal.
        // Reusing the stale item may not run its operation a second time.
        worker.process(&item).await.unwrap();
        drop(worker);
        let finished_tls = tls.finish();
        let attempts = node
            .journal()
            .attempts_for_operation(operation)
            .await
            .unwrap();
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0].status, "completed");
        let history = node
            .journal()
            .attempt_history(&attempts[0].attempt_id)
            .await
            .unwrap();
        assert_eq!(
            history
                .iter()
                .map(|v| v.to_status.as_str())
                .collect::<Vec<_>>(),
            ["dispatched", "completed"]
        );
        let database = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(node.journal().path())
                .read_only(true),
        )
        .await
        .unwrap();
        let scopes: Vec<String> = sqlx::query_scalar("SELECT scope_id FROM host_budget_scopes")
            .fetch_all(&database)
            .await
            .unwrap();
        assert_eq!(scopes.len(), 1);
        let receipt = node
            .journal()
            .host_turn_finalization(&scopes[0])
            .await
            .unwrap()
            .unwrap();
        assert_eq!(receipt.attempt_id(), attempts[0].attempt_id);
        assert_eq!(receipt.parent(), work.reservation.as_ref().unwrap());
        assert_eq!(receipt.measured().calls, Some(1));
        assert_eq!(local.consumed().await, receipt.charge());
        let terminals: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_turn_finalizations")
            .fetch_one(&database)
            .await
            .unwrap();
        assert_eq!(terminals, 1);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        let delivered = node
            .channel()
            .read_thread_context(
                context.tenant_id(),
                context.thread_id(),
                context.reader_id(),
            )
            .await
            .unwrap();
        let delivered: Vec<_> = delivered
            .events()
            .iter()
            .filter(|event| event.body()["content"] == answer)
            .collect();
        assert_eq!(
            delivered.len(),
            1,
            "terminal must actually land in the service"
        );
        assert_eq!(
            delivered[0].event_type(),
            if kind == WorkKind::Revise {
                "thread.revision_submitted"
            } else {
                "thread.contribution_submitted"
            }
        );
        if let Some(target) = target {
            assert_eq!(delivered[0].body()["target_event_id"], target);
        }
        database.close().await;
        let runtime = entries(&fixture.join("runtime-attempts"));
        assert_eq!(runtime.len(), 1);
        let input = std::fs::read(runtime[0].join("task-input.json")).unwrap();
        assert_eq!(input, expected.encoded_payload());
        let text = std::str::from_utf8(&input).unwrap();
        assert!(text.contains("own original Worker words"));
        assert!(!text.contains(blind_words) && !text.contains(foreign_words));
        let console = std::fs::read_to_string(runtime[0].join("vm.stdout")).unwrap();
        let digest = format!("{:x}", Sha256::digest(&input));
        assert!(console.contains(&format!("RB_TASK_INPUT_BYTES {}", input.len())));
        assert!(console.contains(&format!("RB_TASK_INPUT_SHA256 {digest}")));
        assert!(console.contains("RB_GUEST_OBSERVATION task_shell_marker_absent=true"));
        let vm: Value =
            serde_json::from_slice(&std::fs::read(runtime[0].join("vm-receipt.json")).unwrap())
                .unwrap();
        assert_eq!(vm["task_input"]["sha256"], digest);
        assert_eq!(vm["task_input"]["original_file_reverified"], true);
        assert_eq!(vm["task_input"]["node_authority"], false);
        assert_eq!(
            vm["immutable_input_pins"]["initramfs.gz"][1],
            "bfc61672767fd7b31f1956180ac010a7c3130b5a0cc51207112137ead53bbc59"
        );
        let calls: Vec<_> = entries(&fixture.join("attempts"))
            .into_iter()
            .filter(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("call-")
            })
            .collect();
        assert_eq!(calls.len(), 1);
        let request = std::fs::read(calls[0].join("request.json")).unwrap();
        let body: Value = serde_json::from_slice(&request).unwrap();
        assert_eq!(body["max_output_tokens"], 2000);
        let texts: Vec<_> = body["input"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["role"] == "user")
            .flat_map(|v| v["content"].as_array().unwrap())
            .filter(|v| v["type"] == "input_text")
            .map(|v| v["text"].as_str().unwrap())
            .collect();
        assert_eq!(texts.last().copied(), Some(text));
        assert!(!texts
            .iter()
            .any(|v| v.contains(blind_words) || v.contains(foreign_words)));
        let state = &finished_tls["state"];
        assert_eq!(state["threads_consumed"], true);
        assert_eq!(state["handler_errors"], 0);
        let requests = state["requests"].as_array().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0]["body_sha256"],
            format!("{:x}", Sha256::digest(&request))
        );
        assert_eq!(requests[0]["tls"], "TLSv1.3");
        assert_eq!(requests[0]["credential_in_body"], false);
        println!("context Worker {kind:?}: original guest/input/source agreement {} bytes; one actual terminal, delivery, call and attempt; blind/foreign withheld; original joins consumed", input.len());
        drop(listener);
    }
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}
