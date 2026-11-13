//! Actual source EOF/canceled-reader custody, no positive response/Node grant.
use super::super::super::mailbox_consumer::BoundInputs;
use super::super::super::mailbox_source_jobs::MailboxSourceJobs;
use super::source_dispatch::{channel, pin, port, ready, source_key};
use super::*;
use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
use crate::node::mailbox::host::startup::sources::files::WorkerSources;

#[test]
fn mailbox_completed_job_missing_dispatch_spends_claim_and_closed_registration_starts_no_reader() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        for closed in [false, true] {
            let (_fixture, path) = setup();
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
            if closed {
                jobs.request_stop().unwrap();
            }
            let error = jobs.start_completed().unwrap_err();
            assert_eq!(
                error.kind(),
                if closed {
                    io::ErrorKind::BrokenPipe
                } else {
                    io::ErrorKind::WouldBlock
                }
            );
            assert!(!jobs.completed_joined_for_control());
            assert!(jobs.process().completed_data().is_none());
            if !closed {
                assert!(Arc::ptr_eq(
                    &error,
                    &jobs.wait_completed().await.unwrap_err()
                ));
                assert_eq!(
                    jobs.start_completed().unwrap_err().kind(),
                    io::ErrorKind::AlreadyExists
                );
            }
            assert_eq!(jobs.cleanup().await.is_ok(), closed);
            assert!(jobs.cleanup_joined());
            key.close().unwrap();
            assert!(key.is_closed());
        }
    });
}
#[test]
#[ignore = "explicit admitted native host and pinned provider curl8.22.0/OpenSSL3.6.4; actual source Ready/key custody"]
fn mailbox_completed_job_actual_source_eof_canceled_wait_keeps_reader_and_key_until_join() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (fixture, inputs, call, path) = BoundInputs::source_preparation_for_control();
        let weak_inputs = Arc::downgrade(&inputs);
        let cut = Instant::now() + Duration::from_secs(20);
        let key = source_key(&path, &call, cut);
        let (_reserved, port) = port(); // No listener: no successful protected response can exist.
        let (jobs, pair, mut publisher, slot) = ready(&key, &fixture, inputs, &call, port, cut).await;
        let channel = channel();
        let pin = pin(&channel);
        let weak_pin = Arc::downgrade(&pin);
        jobs.start_dispatch(pin.clone()).unwrap();
        jobs.wait_dispatch().await.unwrap();
        let (entered, paused) = mpsc::sync_channel(1);
        let (release, resume) = mpsc::channel();
        jobs.pause_completed_for_control(entered, resume);
        jobs.start_completed().unwrap();
        let mut waiting = Box::pin(jobs.wait_completed());
        let pending = tokio::time::timeout(Duration::from_millis(10), &mut waiting).await;
        drop(waiting); // Retained native thread/result survives the observer.
        paused.recv_timeout(Duration::from_secs(3)).unwrap();
        let first = jobs.process().first_error().unwrap();
        // Actual source EOF is an incomplete frame, never invented metadata.
        let native = jobs.wait_native_for_control().await;
        publisher.finish();
        drop(pin);
        assert!(key.borrower.lock().unwrap().is_none());
        let mut cleanup = Box::pin(slot.join_source_jobs());
        let pending_cleanup = tokio::time::timeout(Duration::from_millis(30), &mut cleanup).await;
        drop(cleanup);
        let source_and_drain = jobs.source_and_drain_joined_for_control();
        let refused = slot.close();
        let storage = key.storage_retained_after_loan_for_control();
        let inputs_held = weak_inputs.upgrade().is_some();
        let pin_held = weak_pin.upgrade().is_some();
        release.send(()).unwrap(); // Release actual native reader before assertions/unwind.
        let joined = slot.join_source_jobs().await;
        assert!(pending.is_err() && pending_cleanup.is_err());
        assert_eq!(first.kind(), io::ErrorKind::UnexpectedEof);
        assert!(native.is_err() && joined.is_err());
        assert!(source_and_drain && storage && inputs_held && pin_held);
        assert!(matches!(refused, Err(error) if error.kind() == io::ErrorKind::WouldBlock));
        assert!(!key.is_closed());
        assert!(jobs.completed_joined_for_control() && jobs.cleanup_joined());
        assert!(jobs.process().completed_data().is_none());
        assert!(Arc::ptr_eq(&first, &jobs.wait_completed().await.unwrap_err()));
        assert!(Arc::ptr_eq(&first, &jobs.process().first_error().unwrap()));
        assert!(matches!(jobs.process().joined_status(), Some(Some(status)) if status.code() == Some(1)));
        assert_eq!(jobs.start_completed().unwrap_err().kind(), io::ErrorKind::BrokenPipe);
        assert!(slot.close().is_err() && key.is_closed());
        drop((jobs, pair, slot));
        assert!(weak_inputs.upgrade().is_none() && weak_pin.upgrade().is_none());
        println!("mailbox completed reader witness: actual source Ready/Dispatch, source1/EOF; canceled observer retains first UnexpectedEof and paused native reader; source/drain joined and key loan returned, key storage close refuses until exact reader join; no completed DATA/body/source0/original Node/accounting proof");
    });
}
