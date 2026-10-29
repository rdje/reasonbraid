//! Qualified action bytes cannot substitute for an original task image.
use super::*;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;

const ACTION_ARTIFACT: &str =
    "target/harness-gateway-probes/guest-composite/eb7d219b4b264e39b5b7ad2879257481";
const ACTION_BYTES: u64 = 165604828;
const ACTION_SHA: &str = "c83566d487ad6b2843751bba30bfcd3f4a4004df52f1bd2a9e04c7ec88b72950";

fn verify_original(file: &mut std::fs::File) {
    assert_eq!(file.metadata().unwrap().len(), ACTION_BYTES);
    file.seek(SeekFrom::Start(0)).unwrap();
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    let mut total = 0;
    loop {
        let count = file.read(&mut buffer).unwrap();
        if count == 0 {
            break;
        }
        total += count as u64;
        assert!(total <= ACTION_BYTES);
        hash.update(&buffer[..count]);
    }
    assert_eq!(total, ACTION_BYTES);
    assert_eq!(format!("{:x}", hash.finalize()), ACTION_SHA);
}

#[tokio::test]
#[ignore = "actual original task startup/qualified wrong action image refusal and direct cleanup; retained native artifacts required"]
async fn bound_native_task_qualified_action_image_refuses_before_ready_or_vm_disk() {
    let root = reasonbraid_core::repository_root().unwrap();
    let artifact = root.join(ACTION_ARTIFACT);
    let receipt: Value = serde_json::from_slice(
        &std::fs::read(artifact.join("current-qualification.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(receipt["work"], ACTION_ARTIFACT);
    assert_eq!(receipt["program_variant"], "serial-actions");
    assert_eq!(receipt["artifacts_qualified"], true);
    assert_eq!(
        receipt["encoding"]["gzip"]["encoded_bytes_known_written"],
        ACTION_BYTES
    );
    assert_eq!(
        receipt["encoding"]["gzip"]["encoded_sha256_complete_chunks"],
        ACTION_SHA
    );
    let path = artifact.join("initramfs.gz");
    let mut original = std::fs::File::open(&path).unwrap();
    assert!(rustix::io::fcntl_getfd(&original)
        .unwrap()
        .contains(rustix::io::FdFlags::CLOEXEC));
    let stamp = original.metadata().unwrap();
    verify_original(&mut original);

    let stub = StubControlPlane::start().await;
    let task_input::TaskFixture {
        fixture,
        node,
        local,
        task,
        parent,
        maximum,
        ..
    } = task_input::original_task(
        &stub,
        "task-wrong-image",
        "Original task must not use a fixture prompt".into(),
    )
    .await;
    let scope = task.scope().clone();
    let expected = task.run().encoded_payload().to_vec();
    host_process::native_inputs(&fixture, None);
    let mut tls = host_complete::TlsFixture::start(&relative(&root, fixture.path()), "positive");
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready");
    let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let base = native_config(&fixture, listener.local_addr().unwrap().port(), 15000);
    assert_ne!(base.artifacts(), ACTION_ARTIFACT);
    let wrong = HostGuestConfig::new(
        base.runtime_profile(),
        ACTION_ARTIFACT,
        base.host_control_port(),
        base.lifetime_ms(),
    )
    .unwrap();
    let prepared = task
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(wrong.prepare_task_broker_sources().unwrap())
        .unwrap();
    prepared.check_startup_admission().await.unwrap();
    let policy = HostGuestCallPolicy::new(
        &relative(&root, &fixture.join("provider.json")),
        port,
        maximum,
        2000,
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
    let readiness = worker
        .receive_ready()
        .map(|ready| ready.scope_id().to_owned());
    let attempted = worker.execution_grant_attempted();
    let published = worker.execution_grant_published();
    let stopped = worker.finish();
    let finished_tls = tls.finish();

    // Original child, imported pool/input and fixture cleanup precede assertions.
    let stopped = stopped.unwrap();
    let error = readiness.unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::UnexpectedEof);
    assert!(stopped.was_started());
    assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
    assert!(stopped.readiness().is_none());
    assert!(!attempted && !published);
    assert_eq!(stopped.into_turn().scope().scope_id, scope.scope_id);
    assert_eq!(finished_tls["state"]["threads_consumed"], true);
    assert!(finished_tls["state"]["requests"]
        .as_array()
        .unwrap()
        .is_empty());
    let attempts: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(attempts.len(), 1);
    assert_eq!(
        std::fs::read(attempts[0].join("task-input.json")).unwrap(),
        expected
    );
    for name in [
        "vm-disk.raw",
        "vm.stdout",
        "vm.stderr",
        "vm-receipt.json",
        "vm-producer-receipt.json",
    ] {
        assert!(
            !attempts[0].join(name).exists(),
            "no VM preparation/execution output {name}"
        );
    }
    assert_eq!(
        node.journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(0)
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
    verify_original(&mut original);
    let named = path.metadata().unwrap();
    assert_eq!(
        (named.dev(), named.ino(), named.len()),
        (stamp.dev(), stamp.ino(), stamp.len())
    );
    println!("actual original task wrong-image refusal: qualified action image {ACTION_BYTES}/{ACTION_SHA} independently read before/after, no task Ready/VM disk/provider/call hold, original input/direct child/TLS cleanup consumed/full parent retained; EOF is not a specific peer-cause attestation");
}
