//! Actual task delivery through the original Node, VM, source and TLS sink.
use super::*;
use reasonbraid_node::{prepare_guest_task, GuestSerialSourcePhase, GuestTaskPhase, GuestTaskRun};
use sha2::{Digest, Sha256};

fn boundary_objective() -> String {
    // Field order does not affect encoded size. The actual original run below
    // independently asserts the exact ceiling after its fixed serialization.
    let empty = json!({"kind":"guest_task","profile":"darwin_arm64_serial_task","version":1,
        "work":{"kind":"contribute","agent_role":"role-one",
        "subject":"original bounded task 雪","objective":""}})
    .to_string()
    .len();
    let remaining = reasonbraid_node::MAX_TASK_PAYLOAD_BYTES - empty;
    "\"".repeat(remaining / 2) + &" ".repeat(remaining % 2)
}

#[tokio::test]
#[ignore = "actual original Node/task VM/source/TLS with distinct/opaque/full-size input; explicitly qualified task artifacts required"]
async fn bound_native_task_original_inputs_reach_actual_provider_on_same_image() {
    let cases = [
        ("simple", "Return the supplied synthetic response for original task alpha.".into()),
        ("opaque", "Task beta: Ω / 日本語\n$(touch /data/workspace/task-evaluated) `touch /data/workspace/task-evaluated`\n\"quoted\"\0".into()),
        ("boundary", boundary_objective()),
    ];
    let mut digests = std::collections::BTreeSet::new();
    for (tag, objective) in cases {
        assert!(digests.insert(native_task(tag, objective).await));
    }
}

pub(super) struct TaskFixture {
    pub fixture: Fixture,
    pub node: Node,
    pub local: std::sync::Arc<LocalBudget>,
    pub task: reasonbraid_node::ActiveGuestTask,
    pub parent: BudgetDimensions,
    pub maximum: HostBudgetLimits,
    pub raw: String,
}

pub(super) struct TaskAttachmentFixture {
    pub fixture: Fixture,
    pub node: Node,
    pub local: std::sync::Arc<LocalBudget>,
    pub attachment: reasonbraid_node::GuestTaskAttachment,
    pub parent: BudgetDimensions,
    pub maximum: HostBudgetLimits,
    pub raw: String,
}

pub(super) async fn original_task(
    stub: &StubControlPlane,
    tag: &str,
    objective: String,
) -> TaskFixture {
    let TaskAttachmentFixture {
        fixture,
        node,
        local,
        mut attachment,
        parent,
        maximum,
        raw,
    } = original_task_attachment(stub, tag, objective).await;
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    let task = attachment.into_active().unwrap();
    TaskFixture {
        fixture,
        node,
        local,
        task,
        parent,
        maximum,
        raw,
    }
}

pub(super) async fn original_task_attachment(
    stub: &StubControlPlane,
    tag: &str,
    objective: String,
) -> TaskAttachmentFixture {
    let parent = BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(6144),
        output_tokens: Some(6144),
        wall_clock_seconds: Some(60),
    };
    let maximum = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(2048),
            output_tokens: Some(2048),
            wall_clock_seconds: Some(10),
        },
        131072,
        131072,
    )
    .unwrap();
    let root_limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(4096),
            output_tokens: Some(4096),
            wall_clock_seconds: Some(30),
        },
        262144,
        262144,
    )
    .unwrap();
    let (fixture, node, local, prepared, work, raw) = task_binding::prepared_with_spec(
        stub,
        tag,
        None,
        chrono::Duration::seconds(25),
        task_binding::TaskSpec {
            parent,
            limits: root_limits,
            objective,
        },
    )
    .await;
    let scope = prepared.scope().clone();
    let run = GuestTaskRun::from_work(&work, scope.deadline.into()).unwrap();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    let attachment = prepare_guest_task(prepared, &run.request(), operation)
        .unwrap()
        .attach();
    TaskAttachmentFixture {
        fixture,
        node,
        local,
        attachment,
        parent,
        maximum,
        raw,
    }
}

async fn native_task(tag: &str, objective: String) -> String {
    let stub = StubControlPlane::start().await;
    let TaskFixture {
        fixture,
        node,
        local,
        task,
        parent,
        maximum,
        ..
    } = original_task(&stub, tag, objective).await;
    let scope = task.scope().clone();
    let expected = task.run().encoded_payload().to_vec();
    if tag == "boundary" {
        assert_eq!(expected.len(), reasonbraid_node::MAX_TASK_PAYLOAD_BYTES);
    }
    let task_sha = format!("{:x}", Sha256::digest(&expected));
    let root = reasonbraid_core::repository_root().unwrap();
    host_process::native_inputs(&fixture, None);
    for path in [
        fixture.join("provider.json"),
        fixture.join("attempts/worker/request.json"),
    ] {
        let mut data: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        data["model"] = json!("reasonbraid-probe-model");
        std::fs::write(path, serde_json::to_vec(&data).unwrap()).unwrap();
    }
    let mut tls = host_complete::TlsFixture::start(&relative(&root, fixture.path()), "positive");
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready");
    let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = native_config(&fixture, listener.local_addr().unwrap().port(), 18000);
    let prepared = task
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(config.prepare_task_broker_sources().unwrap())
        .unwrap();
    let policy = HostGuestCallPolicy::new(
        &relative(&root, &fixture.join("provider.json")),
        port,
        maximum,
        5000,
    )
    .unwrap();
    let worker = prepared
        .launch_serial_broker(
            policy,
            relative(&root, &fixture.join("attempts/worker/certificate.pem")),
            Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap();
    assert_eq!(worker.receive_ready().unwrap().scope_id(), scope.scope_id);
    worker.grant_execution().await.unwrap();
    let mut pump = worker.prepare_serial_source_run().unwrap();
    let mut captured = Vec::new();
    let ended = loop {
        match pump.step().await {
            GuestSerialSourcePhase::SourceReady => {
                let offer = worker.received_broker_call().unwrap();
                // Observational read while original source custody is held.
                // Provider body hash independently connects these actual bytes
                // to the TLS request; copied labels never authorize a source.
                let bytes = std::fs::read(root.join(offer.work()).join("request.json")).unwrap();
                let digest = format!("{:x}", Sha256::digest(&bytes));
                let body: Value = serde_json::from_slice(&bytes).unwrap();
                let texts: Vec<String> = body["input"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|item| item["role"] == "user")
                    .flat_map(|item| item["content"].as_array().unwrap())
                    .filter(|part| part["type"] == "input_text")
                    .map(|part| part["text"].as_str().unwrap().to_owned())
                    .collect();
                let source = pump.sources().last().unwrap();
                let GuestSourceCallCustody::FactRecorded { owner, prior: None } = source.custody()
                else {
                    panic!("original stopped source required");
                };
                captured.push((
                    owner.hold().call_id.clone(),
                    offer.request_sha256().to_owned(),
                    digest,
                    texts,
                ));
            }
            GuestSerialSourcePhase::SourcePublished => {}
            GuestSerialSourcePhase::ExecutionObserved => break true,
            GuestSerialSourcePhase::Failed => break false,
            phase => panic!("unexpected original task pump phase {phase:?}"),
        }
    };
    let first = pump.first_error().map(|error| format!("{error:?}"));
    let observed = pump.observation().map(|value| {
        (
            value.child_exit(),
            value.direct_child_reaped(),
            value.group_signals_confirmed(),
            value.output_complete(),
            value.input_reverified(),
            value.original_deadline_applied(),
            value.broker_response_delivered(),
            value.launch_qualified(),
        )
    });
    let answer = worker
        .received_task_answer()
        .map(|value| value.bytes().to_vec());
    assert!(
        worker.receive_serial_event().is_err(),
        "final receive cannot retry"
    );
    assert_eq!(
        worker.received_task_answer().map(|value| value.bytes()),
        answer.as_deref()
    );
    let cleanup = pump.cleanup().await;
    let parts = pump.into_parts();
    let sources_clean = parts
        .sources()
        .iter()
        .all(|source| source.phase() == GuestSourceCallPhase::SourceConsumed);
    let final_error = parts.error().map(|error| format!("{error:?}"));
    drop(parts); // All actual source owners held through final reception/cleanup.
    let stopped = worker.finish();
    let finished = tls.finish();

    // Every actual source, VM, fixed child and TLS thread has been consumed
    // before assessing qualification observations.
    let stopped = stopped.unwrap();
    assert!(ended, "original task {tag}: {first:?}/{final_error:?}");
    assert_eq!(cleanup, GuestSerialSourcePhase::Closed);
    assert!(sources_clean && final_error.is_none());
    assert_eq!(
        answer.as_deref(),
        Some(b"reasonbraid synthetic startup response".as_slice())
    );
    assert_eq!(
        observed,
        Some((0, true, true, true, true, true, true, false))
    );
    assert_eq!(captured.len(), 1);
    assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
    assert!(stopped.execution_grant_published());
    assert_eq!(stopped.into_turn().scope().scope_id, scope.scope_id);
    let state = &finished["state"];
    assert_eq!(state["threads_consumed"], true);
    assert_eq!(state["handler_errors"], 0);
    let requests = state["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 1);
    let (call, offered, digest, texts) = &captured[0];
    assert_eq!(offered, digest);
    assert_eq!(
        texts.last().map(String::as_str),
        Some(std::str::from_utf8(&expected).unwrap())
    );
    assert_eq!(requests[0]["body_sha256"], *digest);
    assert_eq!(requests[0]["tls"], "TLSv1.3");
    assert_eq!(requests[0]["credential_in_body"], false);
    for field in [
        "path_matches",
        "host_matches",
        "content_type_matches",
        "authorization_matches",
    ] {
        assert_eq!(requests[0][field], true);
    }
    let attempts: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(attempts.len(), 1);
    assert_eq!(
        std::fs::read(attempts[0].join("task-input.json")).unwrap(),
        expected
    );
    let console = std::fs::read_to_string(attempts[0].join("vm.stdout")).unwrap();
    assert!(console.contains(&format!("RB_TASK_INPUT_BYTES {}", expected.len())));
    assert!(console.contains(&format!("RB_TASK_INPUT_SHA256 {task_sha}")));
    assert!(console.contains("RB_GUEST_OBSERVATION task_shell_marker_absent=true"));
    let vm: Value =
        serde_json::from_slice(&std::fs::read(attempts[0].join("vm-receipt.json")).unwrap())
            .unwrap();
    assert_eq!(vm["task_input"]["sha256"], task_sha);
    assert_eq!(vm["task_input"]["original_file_reverified"], true);
    assert_eq!(vm["task_input"]["node_authority"], false);
    assert_eq!(
        vm["immutable_input_pins"]["initramfs.gz"][1],
        "bfc61672767fd7b31f1956180ac010a7c3130b5a0cc51207112137ead53bbc59"
    );
    let facts = node.journal().host_call_facts(call).await.unwrap();
    assert_eq!(facts.len(), 2);
    assert!(matches!(facts[0].event, HostCallEvent::Dispatch));
    assert!(matches!(facts[1].event, HostCallEvent::Completed { .. }));
    assert_eq!(
        node.journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(1)
    );
    assert_eq!(
        node.journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(local.consumed().await, parent);
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    println!("original task {tag}: {} input bytes/hash {task_sha}, original file/guest size+hash/actual source body/independent TLS body agree, one original call and all source/VM/child/TLS cleanup consumed; same fixed image, full outer hold/no task settlement or live provider",expected.len());
    task_sha
}
