//! Actual fixed-source/native current writer controls; no original Node grant.
use super::super::super::mailbox_consumer::BoundInputs;
use super::super::super::mailbox_source_jobs::MailboxSourceJobs;
use super::source_ready::slot;
use super::*;
use crate::node::host_admission::{
    MailboxChannel, MailboxSourceEndpoint, MailboxSourceEnvironment,
};
use crate::node::mailbox::host::startup::sources::files::WorkerSources;
use crate::{MailboxWireOperation, NodeChannel};
use reasonbraid_core::{AgentRoleId, MailboxCommandId, NodeId, TenantId};
use serde_json::{json, Value};
use std::io::Read;
use std::process::{Child, Command, Stdio};

// Test-only publisher attaches the actual opposite bridge. The fixed source
// still consumes its normal capsule before Ready; no Ready/job state is forged.
const PUBLISH: &str = r#"
import sys,json,socket,time
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
from contextlib import ExitStack
from harness_guest_input_capsule import encode_capsule,source_pin
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_fixture import HeldBytes
from probe_harness_mailbox_source_transport import _rights
import harness_private_store as store
base,call=sys.argv[1],json.loads(sys.argv[2])
with ExitStack() as inputs:
    profile=inputs.enter_context(QualifiedProviderProfile(base+'/provider.json'))
    root=inputs.enter_context(store.Directory.root())
    work=inputs.enter_context(root.walk(call['work'],private=True))
    body=inputs.enter_context(HeldBytes(work,'request.json',work.read_file('request.json',maximum=2*1024*1024),maximum=2*1024*1024))
    ca=inputs.enter_context(HeldBytes(work,'certificate.pem',work.read_file('certificate.pem',maximum=4096),maximum=4096))
    fds=[work.fd,body.fd,ca.fd,profile.fd,profile.directory.fd,profile.credential_directory.fd,profile.attempts.fd,profile.root.fd]
    pins=[source_pin(fd,role,work.device) for role,fd in enumerate(fds)]
    bridge=inputs.enter_context(socket.socket(fileno=0))
    _rights(bridge,encode_capsule(call['scope_id'],call['sequence'],pins),fds,time.monotonic()+5)
"#;
pub(super) struct Publisher {
    child: Option<Child>,
    wait_lost: bool,
    lookup: Fixture,
}
impl Publisher {
    fn start(pair: &MailboxChannel, fixture: &Fixture, call: &Value) -> Self {
        let lookup = Fixture::create("mailbox-dispatch-publisher", "private-lookup").unwrap();
        fs::set_permissions(lookup.path(), fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir(lookup.join("empty")).unwrap();
        fs::set_permissions(lookup.join("empty"), fs::Permissions::from_mode(0o700)).unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let base = fixture.path().strip_prefix(&root).unwrap();
        let mut command = Command::new("python3");
        command
            .args(["-I", "-B", "-S", "-X"])
            .arg(format!("pycache_prefix={}", lookup.join("empty").display()))
            .args(["-c", PUBLISH])
            .arg(base)
            .arg(serde_json::to_string(call).unwrap())
            .current_dir(&root)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        pair.attach_first_publisher_for_control(&mut command)
            .unwrap();
        let child = command.spawn().unwrap();
        drop(command); // Retire the parent's actual stdio duplicate.
        Self {
            child: Some(child),
            wait_lost: false,
            lookup,
        }
    }
    fn consume(&mut self) -> io::Result<Option<std::process::Output>> {
        if self.wait_lost {
            return Ok(None);
        }
        let Some(mut child) = self.child.take() else {
            return Ok(None);
        };
        let status = loop {
            match child.wait() {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    self.child = Some(child);
                    self.wait_lost = true;
                    return Err(error);
                }
                Ok(status) => break status,
            }
        };
        // Consume this exact native status before any output/verification error.
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("publisher stdout missing"))?
            .read_to_end(&mut stdout)?;
        child
            .stderr
            .take()
            .ok_or_else(|| io::Error::other("publisher stderr missing"))?
            .read_to_end(&mut stderr)?;
        Ok(Some(std::process::Output {
            status,
            stdout,
            stderr,
        }))
    }
    pub(super) fn finish(&mut self) {
        if let Some(output) = self.consume().unwrap() {
            assert!(
                output.status.success(),
                "publisher {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(output.stdout.is_empty() && output.stderr.is_empty());
            assert_eq!(fs::read_dir(self.lookup.join("empty")).unwrap().count(), 0);
        }
    }
}
impl Drop for Publisher {
    fn drop(&mut self) {
        // A failing source/Ready assertion must still consume the publisher.
        // Cleanup records errors rather than panicking again during unwind.
        match self.consume() {
            Ok(Some(output)) if !output.status.success() => eprintln!(
                "actual publisher cleanup {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            ),
            Err(error) => eprintln!("actual publisher cleanup refused: {error}"),
            _ => {}
        }
    }
}

pub(super) fn pin(channel: &NodeChannel) -> Arc<crate::channel::MailboxLeasePin> {
    Arc::new(
        channel
            .prepare_mailbox_exchange(
                MailboxWireOperation::CheckStart {
                    command_id: MailboxCommandId::new(),
                },
                TenantId::new(),
                AgentRoleId::new(),
            )
            .unwrap()
            .lease_pin(),
    )
}
pub(super) fn source_key(path: &str, call: &Value, cut: Instant) -> Arc<CredentialCell> {
    let root = reasonbraid_core::repository_root().unwrap();
    let raw = fs::read(
        root.join(call["work"].as_str().unwrap())
            .join("request.json"),
    )
    .unwrap();
    let key = Arc::new(CredentialCell::new());
    key.store(HeldMailboxCredential::open(path, "v1", &raw, cut).unwrap())
        .unwrap();
    key
}
pub(super) fn channel() -> NodeChannel {
    let channel = NodeChannel::for_enrollment("http://127.0.0.1:1", NodeId::new().to_string());
    channel.install_mailbox_lease_for_test("controlled-mailbox-dispatch-token".into(), 7);
    channel
}
pub(super) fn port() -> (std::os::fd::OwnedFd, u16) {
    use rustix::net::{AddressFamily, SocketFlags, SocketType};
    let reserved = rustix::net::socket_with(
        AddressFamily::INET,
        SocketType::STREAM,
        SocketFlags::empty(),
        None,
    )
    .unwrap();
    rustix::io::fcntl_setfd(&reserved, rustix::io::FdFlags::CLOEXEC).unwrap();
    rustix::net::bind(
        &reserved,
        &std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 0),
    )
    .unwrap();
    let address =
        std::net::SocketAddrV4::try_from(rustix::net::getsockname(&reserved).unwrap()).unwrap();
    (reserved, address.port()) // No listener/service: a Dispatch cannot reach HTTP.
}
pub(super) async fn ready(
    key: &Arc<CredentialCell>,
    fixture: &Fixture,
    inputs: Arc<BoundInputs>,
    call: &Value,
    port: u16,
    cut: Instant,
) -> (
    Arc<MailboxSourceJobs>,
    Arc<MailboxChannel>,
    Publisher,
    Arc<super::super::super::CredentialSlot>,
) {
    let slot = slot(key);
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
    let root = reasonbraid_core::repository_root().unwrap();
    let base = fixture.path().strip_prefix(root).unwrap().to_str().unwrap();
    let payload = serde_json::to_vec(&json!({"protocol":5,"kind":"prepare_mailbox_source",
        "provider_profile":format!("{base}/provider.json"),"fixture_port":port,
        "lifetime_ms":jobs.remaining_lifetime_ms().unwrap(),"call":call}))
    .unwrap();
    let mut frame = (payload.len() as u32).to_be_bytes().to_vec();
    frame.extend(payload);
    jobs.process().send_preparation(&frame).unwrap();
    let publisher = Publisher::start(&pair, fixture, call);
    jobs.start_ready(inputs, call.clone()).unwrap();
    jobs.wait_ready().await.unwrap(); // Real source adopts eight rights, header and validates full request.
    (jobs, pair, publisher, slot)
}
#[test]
#[ignore = "explicit admitted native host and pinned provider curl8.22.0/OpenSSL3.6.4; no Node/HTTP/VM qualification"]
fn mailbox_dispatch_job_actual_ready_native_write_and_all_joins_precede_key_close() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (fixture, inputs, call, path) = BoundInputs::source_preparation_for_control();
        let weak = Arc::downgrade(&inputs);
        let cut = Instant::now() + Duration::from_secs(20);
        let key = source_key(&path, &call, cut);
        let (_reserved, port) = port();
        let (jobs, pair, mut publisher, slot) =
            ready(&key, &fixture, inputs, &call, port, cut).await;
        let channel = channel();
        let pin = pin(&channel);
        let weak_pin = Arc::downgrade(&pin);
        jobs.start_dispatch(pin.clone()).unwrap();
        jobs.wait_dispatch().await.unwrap();
        assert!(jobs.process().dispatch_written() && jobs.dispatch_joined_for_control());
        assert_eq!(
            jobs.start_dispatch(pin.clone()).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        publisher.finish();
        let cleanup = slot.join_source_jobs().await;
        assert!(cleanup.is_ok(), "{cleanup:?}");
        assert!(jobs.cleanup_joined() && jobs.dispatch_joined_for_control());
        assert!(
            matches!(jobs.process().joined_status(),Some(Some(status)) if status.code()==Some(1))
        );
        assert!(!key.is_closed());
        assert!(jobs.check_dispatch(&pin).is_err()); // Joined/closing source cannot grant current use.
        drop(pin);
        slot.close().unwrap();
        assert!(key.is_closed());
        drop((jobs, pair, slot));
        assert!(weak.upgrade().is_none() && weak_pin.upgrade().is_none());
    });
}
#[test]
#[ignore = "explicit admitted native host and pinned provider curl8.22.0/OpenSSL3.6.4; actual source Ready/key custody"]
fn mailbox_dispatch_job_revoked_after_registration_canceled_wait_retains_key_until_actual_join() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (fixture, inputs, call, path) = BoundInputs::source_preparation_for_control();
        let cut = Instant::now() + Duration::from_secs(20);
        let key = source_key(&path, &call, cut);
        let (_reserved, port) = port();
        let (jobs, pair, mut publisher, slot) =
            ready(&key, &fixture, inputs, &call, port, cut).await;
        let channel = channel();
        let pin = pin(&channel);
        let (before, before_wait) = mpsc::sync_channel(1);
        let (proceed, before_release) = mpsc::channel();
        let (after, after_wait) = mpsc::sync_channel(1);
        let (release, after_release) = mpsc::channel();
        jobs.pause_dispatch_for_control(true, before, before_release);
        jobs.pause_dispatch_for_control(false, after, after_release);
        jobs.start_dispatch(pin.clone()).unwrap();
        before_wait.recv_timeout(Duration::from_secs(2)).unwrap();
        let mut waiting = Box::pin(jobs.wait_dispatch());
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut waiting)
                .await
                .is_err()
        );
        drop(waiting);
        channel.install_mailbox_lease_for_test("controlled-replaced-dispatch-token".into(), 8);
        proceed.send(()).unwrap();
        after_wait.recv_timeout(Duration::from_secs(2)).unwrap();
        let first = jobs.process().first_error().unwrap();
        assert_eq!(first.kind(), io::ErrorKind::PermissionDenied);
        assert!(!jobs.process().dispatch_written());
        jobs.request_stop().unwrap_err(); // Actual source EOF, not a phase/receipt.
        jobs.wait_native_for_control().await.unwrap_err();
        publisher.finish();
        assert!(key.borrower.lock().unwrap().is_none());
        let mut cleanup = Box::pin(slot.join_source_jobs());
        let pending = tokio::time::timeout(Duration::from_millis(30), &mut cleanup).await;
        drop(cleanup);
        let refused = slot.close();
        let held = key.files.lock().unwrap().is_some();
        release.send(()).unwrap(); // Always release actual writer before assertions/unwind.
        let joined = slot.join_source_jobs().await;
        assert!(pending.is_err() && held && !key.is_closed());
        assert!(matches!(refused,Err(error) if error.kind()==io::ErrorKind::WouldBlock));
        assert!(joined.is_err() && jobs.cleanup_joined() && jobs.dispatch_joined_for_control());
        assert!(Arc::ptr_eq(
            &first,
            &jobs.wait_dispatch().await.unwrap_err()
        ));
        assert!(Arc::ptr_eq(&first, &jobs.process().first_error().unwrap()));
        assert!(
            matches!(jobs.process().joined_status(),Some(Some(status)) if status.code()==Some(0))
        );
        assert!(slot.close().is_err() && key.is_closed());
        drop((jobs, pair, slot));
    });
}
#[test]
fn mailbox_dispatch_job_missing_ready_spends_claim_and_closed_registration_starts_no_writer() {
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
            let channel = channel();
            let pin = pin(&channel);
            let error = jobs.start_dispatch(pin.clone()).unwrap_err();
            assert_eq!(
                error.kind(),
                if closed {
                    io::ErrorKind::BrokenPipe
                } else {
                    io::ErrorKind::WouldBlock
                }
            );
            if !closed {
                assert!(Arc::ptr_eq(
                    &error,
                    &jobs.wait_dispatch().await.unwrap_err()
                ));
                assert_eq!(
                    jobs.start_dispatch(pin).unwrap_err().kind(),
                    io::ErrorKind::AlreadyExists
                );
            }
            let cleanup = jobs.cleanup().await;
            assert_eq!(cleanup.is_ok(), closed);
            assert!(jobs.cleanup_joined() && !jobs.dispatch_joined_for_control());
            key.close().unwrap();
            assert!(key.is_closed());
        }
    });
}
