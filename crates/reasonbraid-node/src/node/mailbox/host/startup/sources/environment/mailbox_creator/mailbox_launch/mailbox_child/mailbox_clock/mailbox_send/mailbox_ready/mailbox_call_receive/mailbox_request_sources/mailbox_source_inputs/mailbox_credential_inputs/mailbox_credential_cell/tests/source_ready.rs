//! Actual fixed source/refusal/join controls, no original Call or Ready positive.
use super::super::super::mailbox_consumer::BoundInputs;
use super::super::super::mailbox_source_jobs::MailboxSourceJobs;
use super::super::super::{CredentialSlot, SourceRegistry};
use super::*;
use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
use crate::node::mailbox::host::startup::sources::files::WorkerSources;
use serde_json::json;
fn labels() -> serde_json::Value {
    json!({"protocol":5,"kind":"guest_mailbox_call","scope_id":"physical_ready_only","sequence":1,
        "work":"target/physical-ready-only/call","request_bytes":1,"output_tokens":1,
        "request_sha256":"a".repeat(64),"input_sha256":"b".repeat(64)})
}
pub(super) fn slot(key: &Arc<CredentialCell>) -> Arc<CredentialSlot> {
    Arc::new(CredentialSlot {
        source_jobs: SourceRegistry::new(key.clone()),
        files: key.clone(),
        version: "v1".into(),
        held: AtomicBool::new(false),
        consumer_held: AtomicBool::new(false),
        consumer_clock_held: AtomicBool::new(false),
        consumer_preparation_held: AtomicBool::new(false),
        consumer_certificate: std::sync::OnceLock::new(),
        consumer_sources: std::sync::OnceLock::new(),
    })
}
#[test]
fn mailbox_ready_job_canceled_wait_keeps_reader_files_and_key_until_actual_join() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (_key_fixture, path) = setup();
        let cut = Instant::now() + Duration::from_secs(20);
        let key = cell(&path, cut);
        let slot = slot(&key);
        let files = Arc::new(WorkerSources::open_consumer(cut).unwrap());
        let env = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
        let (endpoint, pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
        let jobs = slot
            .source_jobs
            .claim()
            .unwrap()
            .prepare(env.prepare_builder().unwrap(), endpoint, files)
            .unwrap();
        jobs.start().unwrap();
        jobs.wait_start().await.unwrap();
        jobs.start_clock().unwrap();
        jobs.wait_clock().await.unwrap();
        let payload = serde_json::to_vec(&json!({"protocol":5,"kind":"prepare_mailbox_source",
            "provider_profile":"target/physical-ready-profile.json","fixture_port":4313,
            "lifetime_ms":jobs.remaining_lifetime_ms().unwrap(),"call":labels()}))
        .unwrap();
        let mut frame = (payload.len() as u32).to_be_bytes().to_vec();
        frame.extend(payload);
        jobs.process().send_preparation(&frame).unwrap();
        // Actual source now waits for its eight-lease capsule. Native Ready
        // read blocks on its real private pipe; no Ready/Call owner is forged.
        let (_inputs_fixture, inputs) = BoundInputs::physical_for_control();
        let weak = Arc::downgrade(&inputs);
        let (entered, paused) = mpsc::sync_channel(1);
        let (release, resume) = mpsc::channel();
        jobs.pause_ready_for_control(false, entered, resume);
        jobs.start_ready(inputs.clone(), labels()).unwrap();
        let mut waiting = Box::pin(jobs.wait_ready());
        let pending = tokio::time::timeout(Duration::from_millis(10), &mut waiting).await;
        drop(waiting);
        drop(inputs);
        assert!(pending.is_err());
        drop(pair); // Close the actual original publisher bridge: no eight leases arrive.
        let entered = paused.recv_timeout(Duration::from_secs(2));
        let first = jobs.process().first_error().unwrap();
        let _source_outcome = jobs.wait_native_for_control().await;
        assert!(entered.is_ok());
        assert!(
            key.borrower.lock().unwrap().is_none(),
            "source/key borrower really joined before reader release"
        );
        assert!(weak.upgrade().is_some());
        assert_eq!(
            jobs.start_ready(weak.upgrade().unwrap(), labels())
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        jobs.request_stop().unwrap_err();
        let mut cleanup = Box::pin(slot.join_source_jobs());
        let pending_cleanup = tokio::time::timeout(Duration::from_millis(30), &mut cleanup).await;
        drop(cleanup);
        let refused = slot.close();
        let kept = key.files.lock().unwrap().is_some();
        release.send(()).unwrap(); // Always release native reader before any assertions/unwind.
        let final_cleanup = slot.join_source_jobs().await;
        assert!(pending_cleanup.is_err());
        assert!(
            matches!(&refused, Err(error) if error.kind() == io::ErrorKind::WouldBlock)
                && kept
                && !key.is_closed(),
            "reader still paused: close={refused:?}, storage_present={kept}, key_closed={}",
            key.is_closed()
        );
        assert!(final_cleanup.is_err() && jobs.cleanup_joined() && jobs.ready_joined_for_control());
        assert!(Arc::ptr_eq(&first, &jobs.process().first_error().unwrap()));
        assert!(Arc::ptr_eq(&first, &jobs.wait_ready().await.unwrap_err()));
        assert!(slot.close().is_err());
        assert!(key.is_closed());
        assert!(
            matches!(jobs.process().joined_status(),Some(Some(status)) if status.code()==Some(1))
        );
        drop(jobs);
        drop(slot);
        assert!(weak.upgrade().is_none());
    });
}
#[test]
fn mailbox_ready_job_closed_registration_retains_no_new_reader_and_never_retries() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (_key_fixture, path) = setup();
        let cut = Instant::now() + Duration::from_secs(10);
        let key = cell(&path, cut);
        let files = Arc::new(WorkerSources::open_consumer(cut).unwrap());
        let env = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
        let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
        let jobs = MailboxSourceJobs::prepare(
            env.prepare_builder().unwrap(),
            endpoint,
            files,
            key.clone(),
        )
        .unwrap();
        jobs.request_stop().unwrap();
        let (_fixture, inputs) = BoundInputs::physical_for_control();
        assert_eq!(
            jobs.start_ready(inputs, labels()).unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        assert!(jobs.cleanup().await.is_ok());
        assert!(jobs.cleanup_joined());
        assert!(!jobs.ready_joined_for_control());
        key.close().unwrap();
    });
}
