//! Terminal key storage and borrowed scope. No original slot or job backreference.
use super::mailbox_credential_file::HeldMailboxCredential;
use super::PreparedMailboxHostCredentialStdin;
use crate::MailboxHostError;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread::{self, ThreadId};

// Only this terminal cell travels to a native borrower. The original slot keeps
// a separate Arc; neither cell nor borrow retains a slot, Host or native job.
pub(super) struct CredentialCell {
    files: Mutex<Option<std::sync::Arc<HeldMailboxCredential>>>,
    closing: AtomicBool,
    closed: AtomicBool,
    stdin_attempted: AtomicBool,
    borrower: Mutex<Option<ThreadId>>,
    returned: std::sync::Condvar,
    uncertain: AtomicBool,
}
pub(super) struct CredentialBorrow<'cell> {
    cell: &'cell CredentialCell,
    file: Option<std::sync::Arc<HeldMailboxCredential>>,
    // Native loans belong to the acquiring thread; same-thread close detection
    // stays sound and the actual guard is acquired inside its native job.
    _thread_bound: std::marker::PhantomData<std::rc::Rc<()>>,
}
impl CredentialCell {
    pub(super) fn new() -> Self {
        Self {
            files: Mutex::new(None),
            closing: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            stdin_attempted: AtomicBool::new(false),
            borrower: Mutex::new(None),
            returned: std::sync::Condvar::new(),
            uncertain: AtomicBool::new(false),
        }
    }
    pub(super) fn is_closing(&self) -> bool {
        self.closing.load(Ordering::Acquire)
    }
    pub(super) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
    #[cfg(test)]
    pub(super) fn storage_retained_after_loan_for_control(&self) -> bool {
        !self.is_closed()
            && self.borrower.lock().unwrap().is_none()
            && self.files.lock().unwrap().is_some()
    }
    /// Stop admission/current use without waiting for a native loan or
    /// retiring its actual storage. Cleanup can now request source EOF/join.
    pub(super) fn stop(&self) {
        self.closing.store(true, Ordering::Release);
    }
    fn open(&self) -> Result<(), MailboxHostError> {
        if self.is_closing() {
            return Err(MailboxHostError::CredentialInputsClosed);
        }
        if self.uncertain.load(Ordering::Acquire) {
            return Err(MailboxHostError::CredentialInputsIncomplete);
        }
        Ok(())
    }
    pub(super) fn store(&self, file: HeldMailboxCredential) -> Result<(), MailboxHostError> {
        self.open()?;
        let mut files = self
            .files
            .lock()
            .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
        self.open()?;
        if files.is_some() {
            return Err(MailboxHostError::CredentialInputsClaimed);
        }
        *files = Some(std::sync::Arc::new(file));
        Ok(())
    }
    /// Only an actual native consumer holds this long scope. Current metadata
    /// checks borrow storage briefly and never wait for this loan to return.
    pub(super) fn borrow(&self) -> Result<CredentialBorrow<'_>, MailboxHostError> {
        self.open()?;
        let mut active = self
            .borrower
            .lock()
            .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
        self.open()?;
        if active.is_some() {
            return Err(MailboxHostError::CredentialInputsClaimed);
        }
        let files = self
            .files
            .lock()
            .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
        self.open()?;
        let file = files
            .as_ref()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .clone();
        *active = Some(thread::current().id());
        drop(files);
        drop(active);
        let borrowed = CredentialBorrow {
            cell: self,
            file: Some(file),
            _thread_bound: std::marker::PhantomData,
        };
        borrowed.check()?;
        Ok(borrowed)
    }
    pub(super) fn check(&self) -> Result<(), MailboxHostError> {
        self.open()?;
        let files = self
            .files
            .lock()
            .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
        self.open()?;
        files
            .as_ref()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .check()
            .map_err(MailboxHostError::Source)?;
        self.open()
    }
    pub(super) fn prepare_stdin(
        &self,
    ) -> Result<PreparedMailboxHostCredentialStdin<'_>, MailboxHostError> {
        if self.stdin_attempted.swap(true, Ordering::AcqRel) {
            return Err(MailboxHostError::CredentialInputsClaimed);
        }
        let borrowed = self.borrow()?;
        let reader = borrowed
            .file
            .as_ref()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .stdin_pipe()
            .map_err(MailboxHostError::Source)?;
        borrowed.check()?;
        let loan = PreparedMailboxHostCredentialStdin { reader, borrowed };
        loan.check()?;
        Ok(loan)
    }
    pub(super) fn close(&self) -> io::Result<()> {
        self.stop();
        let (mut active, mut poison) = match self.borrower.lock() {
            Ok(active) => (active, false),
            Err(poison) => (poison.into_inner(), true),
        };
        if active.as_ref() == Some(&thread::current().id()) {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "original mailbox credential borrow must end before same-thread close",
            ));
        }
        while active.is_some() {
            active = match self.returned.wait(active) {
                Ok(active) => active,
                Err(error) => {
                    poison = true;
                    error.into_inner()
                }
            };
        }
        // Native loans have dropped their actual file Arc before clearing the
        // active marker. Brief current checks serialize only this final drain.
        let mut files = match self.files.lock() {
            Ok(files) => files,
            Err(error) => {
                poison = true;
                error.into_inner()
            }
        };
        drop(files.take());
        self.closed.store(true, Ordering::Release);
        if poison || self.uncertain.load(Ordering::Acquire) {
            return Err(io::Error::other(
                "original mailbox credential bookkeeping poisoned",
            ));
        }
        Ok(())
    }
}
impl Drop for CredentialBorrow<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.cell.uncertain.store(true, Ordering::Release);
        }
        // Release actual native file custody before allowing storage retirement.
        drop(self.file.take());
        *self.cell.borrower.lock().unwrap_or_else(|p| p.into_inner()) = None;
        self.cell.returned.notify_all();
    }
}
impl CredentialBorrow<'_> {
    pub(super) fn check(&self) -> Result<(), MailboxHostError> {
        self.cell.open()?;
        self.file
            .as_ref()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .check()
            .map_err(MailboxHostError::Source)?;
        self.cell.open()
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    mod source_completed;
    mod source_dispatch;
    mod source_ready;
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{mpsc, Arc};
    use std::time::{Duration, Instant};

    struct SourceProbe {
        control: Option<crate::node::host_admission::MailboxSourceControl>,
        stop: crate::node::host_admission::MailboxSourceStop,
        command: Option<std::process::Command>,
        child: Option<std::process::Child>,
        wait_lost: bool,
    }
    impl SourceProbe {
        fn finish(&mut self) -> std::io::Result<std::process::ExitStatus> {
            let close = self.stop.cancel().err();
            let status = loop {
                match self.child.as_mut().unwrap().wait() {
                    Ok(status) => break status,
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        self.wait_lost = true;
                        return Err(error);
                    }
                }
            };
            self.child.take(); // Exact direct wait consumed; never wait/signal again.
            match close {
                Some(error) => Err(error),
                None => Ok(status),
            }
        }
    }
    impl Drop for SourceProbe {
        fn drop(&mut self) {
            if self.child.is_some() && !self.wait_lost {
                if let Err(error) = self.finish() {
                    eprintln!("actual source-control probe cleanup refused: {error}");
                }
            }
        }
    }

    fn setup() -> (Fixture, String) {
        let fixture = Fixture::create("mailbox-credential-tests", "actual-cell").unwrap();
        fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let named = fixture.join("credential.json");
        fs::write(
            &named,
            b"{\"version\":\"v1\",\"kind\":\"api-key\",\"value\":\"synthetic-mailbox-only\"}",
        )
        .unwrap();
        fs::set_permissions(&named, fs::Permissions::from_mode(0o600)).unwrap();
        let path = named
            .strip_prefix(reasonbraid_core::repository_root().unwrap())
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        (fixture, path)
    }
    fn cell(path: &str, cut: Instant) -> Arc<CredentialCell> {
        let cell = Arc::new(CredentialCell::new());
        cell.store(HeldMailboxCredential::open(path, "v1", b"{}", cut).unwrap())
            .unwrap();
        cell
    }
    #[test]
    fn native_three_role_header_bootstrap_reaches_fixed_main_clock_and_preserves_old_refusal() {
        use crate::node::host_admission::{MailboxSourceControl, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        use std::io::Read;
        use std::os::fd::OwnedFd;
        use std::os::unix::net::UnixStream;
        use std::process::Stdio;
        for generic in [false, true] {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let cell = cell(&path, cut);
            let sources = WorkerSources::open_consumer(cut).unwrap();
            let environment = MailboxSourceEnvironment::open(cut).unwrap();
            let mut control = MailboxSourceControl::create().unwrap();
            let (_bridge_peer, bridge) = UnixStream::pair().unwrap();
            let (mut reply, reply_writer) = std::io::pipe().unwrap();
            let loan = cell.prepare_stdin().unwrap();
            let mut command = environment.fixed_command_for_control().unwrap();
            command
                .stdin(control.take_stdin().unwrap())
                .stdout(Stdio::from(OwnedFd::from(bridge)))
                .stderr(Stdio::from(reply_writer));
            let mut probe = SourceProbe {
                stop: control.stop_handle(),
                control: Some(control),
                command: Some(command),
                child: None,
                wait_lost: false,
            };
            environment
                .spawn_fixed_for_control(&mut probe.command, &mut probe.child)
                .unwrap();
            // Existing native helper registered actual Child before dropping
            // the builder; no assertion/inspection can strand it.
            let published = if generic {
                probe
                    .control
                    .as_mut()
                    .unwrap()
                    .publish_generic_for_control(cut)
                    .is_ok()
            } else {
                loan.publish_source_control(probe.control.as_mut().unwrap(), cut)
                    .is_ok()
            };
            let expected = b"RB-MAILBOX-SOURCE-CLOCK-1\n";
            let mut clock = vec![0; expected.len()];
            let received = probe
                .control
                .as_ref()
                .unwrap()
                .read_exact_until(&mut clock, cut);
            let duplicate_refused = generic
                || loan
                    .publish_source_control(probe.control.as_mut().unwrap(), cut)
                    .is_err();
            let status = probe.finish(); // Original EOF/direct wait while loan/files remain held.
            let key_held = loan.check().is_ok() && sources.check().is_ok();
            let mut output = Vec::new();
            let read = if status.is_ok() {
                reply.read_to_end(&mut output)
            } else {
                Err(std::io::Error::other(
                    "source wait did not confirm reply EOF",
                ))
            };
            drop(loan);
            let closed = cell.close();
            assert!(published);
            if generic {
                assert!(
                    received.is_err(),
                    "two-role bootstrap must not produce source clock"
                );
            } else {
                assert!(received.is_ok());
                assert_eq!(clock, expected);
            }
            assert!(duplicate_refused);
            assert!(matches!(status, Ok(value) if value.code() == Some(1)));
            assert!(key_held && closed.is_ok());
            assert!(
                read.is_ok() && output.is_empty(),
                "no unframed response/error on private reply"
            );
        }
        println!("mailbox native source bootstrap witness: actual fixed main receives original two pipes/actual key loan and emits exact clock; generic2 roles refuse, duplicate3-role publication refuses; original EOF/direct source1 wait and all pipes/loan/key/files consumed before retirement; no Call/capsule/POST/Node/grant qualification");
    }

    #[test]
    fn native_source_stop_joins_child_while_actual_publisher_and_key_loan_remain_paused() {
        use crate::node::host_admission::{MailboxSourceControl, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        use std::io::Read;
        use std::os::fd::OwnedFd;
        use std::os::unix::net::UnixStream;
        use std::process::Stdio;
        let (_fixture, path) = setup();
        let cut = Instant::now() + Duration::from_secs(5);
        let cell = cell(&path, cut);
        let sources = WorkerSources::open_consumer(cut).unwrap();
        let environment = MailboxSourceEnvironment::open(cut).unwrap();
        let mut control = MailboxSourceControl::create().unwrap();
        let (_bridge_peer, bridge) = UnixStream::pair().unwrap();
        let (mut reply, reply_writer) = std::io::pipe().unwrap();
        let mut command = environment.fixed_command_for_control().unwrap();
        command
            .stdin(control.take_stdin().unwrap())
            .stdout(Stdio::from(OwnedFd::from(bridge)))
            .stderr(Stdio::from(reply_writer));
        let mut probe = SourceProbe {
            stop: control.stop_handle(),
            control: Some(control),
            command: Some(command),
            child: None,
            wait_lost: false,
        };
        environment
            .spawn_fixed_for_control(&mut probe.command, &mut probe.child)
            .unwrap();
        let control = probe.control.take().unwrap();
        std::thread::scope(|scope| {
            let native_cell = cell.clone();
            let (ready_tx, ready_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let publisher = scope.spawn(move || {
                let mut control = control;
                let loan = native_cell.prepare_stdin().unwrap();
                ready_tx.send(()).unwrap();
                if release_rx.recv_timeout(Duration::from_secs(2)).is_err() {
                    return false;
                }
                let refused = loan.publish_source_control(&mut control, cut).is_err();
                refused
                    && loan.borrowed.file.as_ref().unwrap().check().is_ok()
                    && rustix::io::fcntl_getfd(&loan.reader).is_ok()
            });
            let ready = ready_rx.recv_timeout(Duration::from_secs(2)).is_ok();
            cell.stop();
            let stopped = probe.stop.cancel();
            let status = probe.finish();
            let held_after_child = ready
                && !publisher.is_finished()
                && !cell.is_closed()
                && cell.files.lock().unwrap().is_some()
                && cell.borrower.lock().unwrap().is_some()
                && sources.check().is_ok();
            // Always release/join actual publisher before assertions/key drain.
            let _ = release_tx.send(());
            let joined = publisher.join();
            let closed = cell.close();
            let mut output = Vec::new();
            let read = if status.is_ok() {
                reply.read_to_end(&mut output)
            } else {
                Err(std::io::Error::other(
                    "source wait did not confirm reply EOF",
                ))
            };
            assert!(stopped.is_ok());
            assert!(matches!(status, Ok(value) if value.code()==Some(1)));
            assert!(
                held_after_child,
                "source must join before paused publisher/loan returns"
            );
            assert!(matches!(joined, Ok(true)) && closed.is_ok());
            assert!(read.is_ok() && output.is_empty());
        });
        println!("mailbox independent source-stop witness: actual fixed source Child EOF/direct wait completes while native publisher owns mutable control/key loan paused; original storage/header held through child join, then actual publisher join/key close; no Call/POST/Node/grant qualification");
    }

    #[test]
    fn terminal_fixed_source_jobs_hold_actual_key_through_clock_source_wait_and_alias_loss() {
        use super::super::mailbox_source_jobs::MailboxSourceJobs;
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let key = cell(&path, cut);
            let files = Arc::new(WorkerSources::open_consumer(cut).unwrap());
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _original_pair) =
                MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = MailboxSourceJobs::prepare(
                environment.prepare_builder().unwrap(),
                endpoint.clone(),
                files,
                key.clone(),
            )
            .unwrap();
            let retained = jobs.clone(); // Physical retained-owner stand-in, no original Node fixture.
            let weak = Arc::downgrade(&jobs);
            jobs.start().unwrap();
            assert!(jobs.start().is_err());
            let end = Instant::now() + Duration::from_secs(2);
            while !jobs.process().control_published()
                && jobs.process().first_error().is_none()
                && Instant::now() < end
            {
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            let clock = jobs.process().receive_clock();
            let duplicate_clock = jobs.process().receive_clock();
            let current_key = key.check(); // Must not wait for native key loan/source use.
            let actual_borrow = key.borrower.lock().unwrap().is_some();
            let repeated = MailboxSourceJobs::prepare(
                environment.prepare_builder().unwrap(),
                endpoint,
                Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                key.clone(),
            );
            drop(jobs);
            let kept = weak.upgrade().is_some();
            let cleanup = retained.cleanup().await;
            let status = retained.process().joined_status();
            let first = retained.process().first_error();
            drop(retained);
            let no_cycle = weak.upgrade().is_none();
            let closed = key.close();
            assert!(clock.is_ok() && duplicate_clock.is_err());
            assert!(current_key.is_ok() && actual_borrow);
            assert!(repeated.is_err() && kept && no_cycle);
            assert!(cleanup.is_ok() && first.is_none());
            assert!(matches!(status,Some(Some(value)) if value.code()==Some(1)));
            assert!(closed.is_ok());
        });
        println!("mailbox terminal source jobs witness: opaque actual builder/original physical pair, actual fixed source clock/native thread/key loan held through EOF/direct wait; duplicate job/clock/endpoint refuse without replacing first owner; caller alias loss retains original handles, exact cleanup then no ownership cycle; no original Call/Node/grant qualification");
    }

    #[test]
    fn terminal_source_jobs_closed_before_start_preserve_refusal_without_source_spawn() {
        use super::super::mailbox_source_jobs::MailboxSourceJobs;
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let key = cell(&path, cut);
            let files = Arc::new(WorkerSources::open_consumer(cut).unwrap());
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = MailboxSourceJobs::prepare(
                environment.prepare_builder().unwrap(),
                endpoint,
                files,
                key.clone(),
            )
            .unwrap();
            let cleanup = jobs.cleanup().await;
            let start = jobs.start();
            assert!(cleanup.is_ok() && start.is_err());
            assert!(matches!(jobs.process().joined_status(), Some(None)));
            assert!(key.close().is_ok());
        });
    }

    #[test]
    fn terminal_source_jobs_refuse_foreign_cut_without_reissuing_actual_pair() {
        use super::super::mailbox_source_jobs::MailboxSourceJobs;
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let (_fixture, path) = setup();
        let cut = Instant::now() + Duration::from_secs(5);
        let key = cell(&path, cut);
        let files = Arc::new(WorkerSources::open_consumer(cut).unwrap());
        let wrong =
            Arc::new(MailboxSourceEnvironment::open(cut - Duration::from_millis(1)).unwrap());
        let correct = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
        let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
        assert!(MailboxSourceJobs::prepare(
            wrong.prepare_builder().unwrap(),
            endpoint.clone(),
            files.clone(),
            key.clone()
        )
        .is_err());
        assert!(MailboxSourceJobs::prepare(
            correct.prepare_builder().unwrap(),
            endpoint.clone(),
            files,
            key.clone()
        )
        .is_err());
        endpoint.check().unwrap(); // Original physical custody remains; no new handoff.
        key.close().unwrap();
    }

    #[test]
    fn terminal_source_jobs_keep_first_start_refusal_after_confirmed_no_child_cleanup() {
        use super::super::mailbox_source_jobs::MailboxSourceJobs;
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let key = cell(&path, cut);
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = MailboxSourceJobs::prepare(
                environment.prepare_builder().unwrap(),
                endpoint,
                Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                key.clone(),
            )
            .unwrap();
            jobs.process().stop().unwrap();
            jobs.start().unwrap(); // Actual native thread, original stop already set.
            jobs.wait_native_for_control().await.unwrap_err();
            let first = jobs.cleanup().await.unwrap_err();
            let cause = jobs.process().first_error().unwrap();
            let again = jobs.cleanup().await.unwrap_err();
            assert_eq!(first.kind(), std::io::ErrorKind::BrokenPipe);
            assert_eq!(cause.kind(), std::io::ErrorKind::BrokenPipe);
            assert!(Arc::ptr_eq(&first, &again));
            assert!(Arc::ptr_eq(&cause, &jobs.process().first_error().unwrap()));
            assert!(matches!(jobs.process().joined_status(), Some(None)));
            assert!(key.close().is_ok());
        });
    }

    #[test]
    fn terminal_source_jobs_native_panic_keeps_loan_until_actual_child_join() {
        use super::super::mailbox_source_jobs::MailboxSourceJobs;
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let key = cell(&path, cut);
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = MailboxSourceJobs::prepare(
                environment.prepare_builder().unwrap(), endpoint,
                Arc::new(WorkerSources::open_consumer(cut).unwrap()), key.clone(),
            ).unwrap();
            jobs.process().panic_after_publish_for_control();
            jobs.start().unwrap();
            let native = jobs.wait_native_for_control().await;
            let joined_before_loan_return = jobs.process().joined_status();
            let borrower_returned = key.borrower.lock().unwrap().is_none();
            // Consume the actual Child even on the red path, before assertions.
            let cleanup = jobs.cleanup().await;
            let joined_after_cleanup = jobs.process().joined_status();
            let closed = key.close();
            eprintln!("actual panic observation: joined before native loan return={joined_before_loan_return:?}; after cleanup={joined_after_cleanup:?}; native error={}; cleanup error={}; credential close error={}", native.is_err(),cleanup.is_err(),closed.is_err());
            assert!(native.is_err() && cleanup.is_err() && closed.is_err() && key.is_closed());
            assert!(borrower_returned);
            assert!(matches!(joined_after_cleanup,Some(Some(status)) if status.code()==Some(1)));
            assert!(matches!(joined_before_loan_return,Some(Some(status)) if status.code()==Some(1)),
                "native panic returned its actual key loan before direct source wait: {joined_before_loan_return:?}");
        });
        println!("mailbox native panic witness: actual fixed source and roles published; panic retains original payload, direct Child wait finishes before key-loan unwind; native failure and cleanup stay conservative");
    }

    #[test]
    fn terminal_source_jobs_canceled_cleanup_keeps_actual_native_loan_until_recovery() {
        use super::super::mailbox_source_jobs::MailboxSourceJobs;
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let key = cell(&path, cut);
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = MailboxSourceJobs::prepare(
                environment.prepare_builder().unwrap(),
                endpoint,
                Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                key.clone(),
            )
            .unwrap();
            let (entered_tx, entered_rx) = mpsc::sync_channel(1);
            let (release_tx, release_rx) = mpsc::channel();
            jobs.pause_for_control(false, entered_tx, release_rx); // After exact source wait, before native loan return.
            jobs.start().unwrap();
            let end = Instant::now() + Duration::from_secs(2);
            while !jobs.process().control_published()
                && jobs.process().first_error().is_none()
                && Instant::now() < end
            {
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            let clock = jobs.process().receive_clock();
            let mut cleanup = Box::pin(jobs.cleanup());
            let pending = std::future::poll_fn(|cx| {
                std::task::Poll::Ready(std::future::Future::poll(cleanup.as_mut(), cx).is_pending())
            })
            .await;
            drop(cleanup); // Same retained cleanup job and start handle remain owned.
            let paused = entered_rx.recv_timeout(Duration::from_secs(2));
            let retained_cleanup = jobs.cleanup_registered_for_control();
            let source_joined = jobs.process().joined_status();
            let loan_held = key.borrower.lock().unwrap().is_some();
            let storage_held = key.files.lock().unwrap().is_some() && !key.is_closed();
            let admission_closed = key.is_closing() && key.check().is_err();
            let late_start = jobs.start();
            let mut recovered = Box::pin(jobs.cleanup());
            let still_pending = std::future::poll_fn(|cx| {
                std::task::Poll::Ready(
                    std::future::Future::poll(recovered.as_mut(), cx).is_pending(),
                )
            })
            .await;
            let released = release_tx.send(()); // Always release before assertions.
            let result = recovered.await;
            let native = jobs.wait_native_for_control().await;
            let closed = key.close();
            assert!(
                clock.is_ok() && pending && still_pending && paused.is_ok() && released.is_ok()
            );
            assert!(
                retained_cleanup
                    && loan_held
                    && storage_held
                    && admission_closed
                    && late_start.is_err()
            );
            assert!(matches!(source_joined,Some(Some(status)) if status.code()==Some(1)));
            assert!(result.is_ok() && native.is_ok() && closed.is_ok());
            assert!(key.borrower.lock().unwrap().is_none() && key.is_closed());
        });
        println!("mailbox canceled cleanup witness: original key admission/EOF stopped; actual source1/direct wait while native thread/key loan remain paused; first cleanup future dropped, retained native cleanup/start handles recovered, no late start; release and actual joins precede key storage close");
    }

    #[test]
    fn terminal_source_jobs_canceled_start_cleanup_preserves_actual_first_stop_fault() {
        use super::super::mailbox_source_jobs::MailboxSourceJobs;
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let key = cell(&path, cut);
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = MailboxSourceJobs::prepare(
                environment.prepare_builder().unwrap(),
                endpoint,
                Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                key.clone(),
            )
            .unwrap();
            let (entered_tx, entered_rx) = mpsc::sync_channel(1);
            let (release_tx, release_rx) = mpsc::channel();
            jobs.pause_for_control(true, entered_tx, release_rx); // Actual native key loan, no Child yet.
            jobs.start().unwrap();
            let paused = entered_rx.recv_timeout(Duration::from_secs(2));
            jobs.process().poison_stop_for_control(); // Actual original writer lock, not a supplied error/row.
            let mut cleanup = Box::pin(jobs.cleanup());
            let pending = std::future::poll_fn(|cx| {
                std::task::Poll::Ready(std::future::Future::poll(cleanup.as_mut(), cx).is_pending())
            })
            .await;
            drop(cleanup);
            let first = jobs.process().first_error();
            let loan_held = key.borrower.lock().unwrap().is_some();
            let storage_held = key.files.lock().unwrap().is_some() && !key.is_closed();
            let released = release_tx.send(()); // All actual threads consumed even on assertion failure.
            let result = jobs.cleanup().await;
            let again = jobs.cleanup().await;
            let joined = jobs.process().joined_status();
            let closed = key.close();
            assert!(paused.is_ok() && pending && loan_held && storage_held && released.is_ok());
            let first = first.expect("stop failure retained before await");
            assert_eq!(first.kind(), std::io::ErrorKind::InvalidData);
            assert!(first.to_string().contains("pipe writer poisoned"));
            assert!(
                Arc::ptr_eq(&first, &result.unwrap_err())
                    && Arc::ptr_eq(&first, &again.unwrap_err())
            );
            assert!(matches!(joined, Some(None)) && closed.is_ok());
        });
        println!("mailbox first-stop-fault witness: acquiring native thread holds actual key loan before start; actual writer poison/stop error retained before canceled cleanup await; later BrokenPipe cannot replace original Arc; no Child created, actual native/cleanup handles consumed before storage close");
    }

    #[test]
    fn terminal_source_registry_lost_claim_is_unreissuable_and_closes_without_child() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cell = cell(&path, Instant::now() + Duration::from_secs(5));
            let slot = Arc::new(super::super::CredentialSlot {
                source_jobs: super::super::SourceRegistry::new(cell.clone()),
                files: cell.clone(),
                version: "v1".into(),
                held: AtomicBool::new(false),
                consumer_certificate: std::sync::OnceLock::new(),
                consumer_sources: std::sync::OnceLock::new(),
                consumer_held: AtomicBool::new(false),
                consumer_clock_held: AtomicBool::new(false),
                consumer_preparation_held: AtomicBool::new(false),
            });
            let claim = slot.source_jobs.claim().unwrap();
            drop(claim); // Caller canceled during a later wait; original claim is not reset.
            assert!(slot.source_jobs.claim().is_err());
            assert!(slot.source_jobs.retained_for_control().is_none());
            slot.source_jobs.cleanup().await.unwrap();
            assert!(cell.is_closing() && !cell.is_closed() && cell.files.lock().unwrap().is_some());
            slot.close().unwrap();
            assert!(cell.is_closed());
        });
    }

    #[test]
    fn terminal_source_registry_retains_actual_jobs_across_canceled_caller_cleanup() {
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let cell = cell(&path, cut);
            let slot = Arc::new(super::super::CredentialSlot {
                source_jobs: super::super::SourceRegistry::new(cell.clone()),
                files: cell.clone(),
                version: "v1".into(),
                held: AtomicBool::new(false),
                consumer_certificate: std::sync::OnceLock::new(),
                consumer_sources: std::sync::OnceLock::new(),
                consumer_held: AtomicBool::new(false),
                consumer_clock_held: AtomicBool::new(false),
                consumer_preparation_held: AtomicBool::new(false),
            });
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = slot
                .source_jobs
                .claim()
                .unwrap()
                .prepare(
                    environment.prepare_builder().unwrap(),
                    endpoint,
                    Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                )
                .unwrap();
            let actual = slot.source_jobs.retained_for_control().unwrap();
            let same = Arc::ptr_eq(&jobs, &actual);
            drop(actual);
            let weak_job = Arc::downgrade(&jobs);
            let weak_slot = Arc::downgrade(&slot);
            let (entered_tx, entered_rx) = mpsc::sync_channel(1);
            let (release_tx, release_rx) = mpsc::channel();
            jobs.pause_for_control(false, entered_tx, release_rx);
            jobs.start().unwrap();
            let end = Instant::now() + Duration::from_secs(2);
            while !jobs.process().control_published()
                && jobs.process().first_error().is_none()
                && Instant::now() < end
            {
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            let clock = jobs.process().receive_clock();
            drop(jobs); // Actual original credential slot, not a separate stand-in, now owns the only job Arc.
            let mut cleanup = Box::pin(slot.source_jobs.cleanup());
            let pending = std::future::poll_fn(|cx| {
                std::task::Poll::Ready(std::future::Future::poll(cleanup.as_mut(), cx).is_pending())
            })
            .await;
            drop(cleanup);
            let paused = entered_rx.recv_timeout(Duration::from_secs(2));
            let held = cell.borrower.lock().unwrap().is_some() && !cell.is_closed();
            let duplicate = slot.source_jobs.claim();
            let released = release_tx.send(()); // Consume every actual native handle before assertions.
            let recovered = slot.source_jobs.cleanup().await;
            let actual = slot.source_jobs.retained_for_control().unwrap();
            let status = actual.process().joined_status();
            drop(actual);
            let closed = slot.close();
            drop(slot);
            assert!(
                same && clock.is_ok()
                    && pending
                    && paused.is_ok()
                    && held
                    && duplicate.is_err()
                    && released.is_ok()
            );
            assert!(recovered.is_ok() && closed.is_ok());
            assert!(matches!(status,Some(Some(value)) if value.code()==Some(1)));
            assert!(
                weak_job.upgrade().is_none() && weak_slot.upgrade().is_none() && cell.is_closed()
            );
        });
        println!("mailbox original-slot registry witness: original CredentialSlot retains same actual fixed source/native jobs before caller waits; caller alias and cleanup future lost while actual native loan paused; same registry recovers exact source1/thread joins, key closes afterward, no slot/job cycle; physical fixture is not original prepared Call admission");
    }

    #[test]
    fn terminal_source_registry_preserves_first_physical_prepare_failure_without_reissue() {
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let cell = cell(&path, cut);
            let registry = super::super::SourceRegistry::new(cell.clone());
            let environment =
                Arc::new(MailboxSourceEnvironment::open(cut - Duration::from_millis(1)).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let first = registry
                .claim()
                .unwrap()
                .prepare(
                    environment.prepare_builder().unwrap(),
                    endpoint,
                    Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                )
                .err()
                .unwrap();
            let duplicate = registry.claim().err().unwrap();
            let cleanup = registry.cleanup().await.unwrap_err();
            let again = registry.cleanup().await.unwrap_err();
            assert!(
                Arc::ptr_eq(&first, &duplicate)
                    && Arc::ptr_eq(&first, &cleanup)
                    && Arc::ptr_eq(&first, &again)
            );
            assert!(registry.retained_for_control().is_none());
            cell.close().unwrap();
        });
    }

    #[test]
    fn terminal_source_registry_closing_refuses_late_claim_preparation() {
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let cell = cell(&path, cut);
            let registry = super::super::SourceRegistry::new(cell.clone());
            let claim = registry.claim().unwrap();
            registry.request_stop().unwrap();
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            assert!(claim
                .prepare(
                    environment.prepare_builder().unwrap(),
                    endpoint,
                    Arc::new(WorkerSources::open_consumer(cut).unwrap())
                )
                .is_err());
            assert!(registry.claim().is_err() && registry.retained_for_control().is_none());
            registry.cleanup().await.unwrap();
            cell.close().unwrap();
        });
    }

    #[test]
    fn terminal_root_credential_close_cannot_retire_storage_before_unstarted_job_drain() {
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let cell = cell(&path, cut);
            let slot = super::super::CredentialSlot {
                source_jobs: super::super::SourceRegistry::new(cell.clone()),
                files: cell.clone(),
                version: "v1".into(),
                held: AtomicBool::new(false),
                consumer_certificate: std::sync::OnceLock::new(),
                consumer_sources: std::sync::OnceLock::new(),
                consumer_held: AtomicBool::new(false),
                consumer_clock_held: AtomicBool::new(false),
                consumer_preparation_held: AtomicBool::new(false),
            }; // Deliberately incomplete original typed slot; cleanup needs no held alias.
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = slot
                .source_jobs
                .claim()
                .unwrap()
                .prepare(
                    environment.prepare_builder().unwrap(),
                    endpoint,
                    Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                )
                .unwrap();
            let close = slot.close().unwrap_err();
            assert_eq!(close.kind(), std::io::ErrorKind::WouldBlock);
            assert!(cell.is_closing() && !cell.is_closed() && cell.files.lock().unwrap().is_some());
            assert!(!slot.cleanup_joined() && jobs.start().is_err());
            slot.join_source_jobs().await.unwrap();
            assert!(matches!(jobs.process().joined_status(), Some(None)));
            assert!(!slot.cleanup_joined()); // Joined jobs alone do not mean key storage closed.
            slot.close().unwrap();
            assert!(slot.cleanup_joined() && cell.is_closed());
        });
    }

    #[test]
    fn terminal_root_credential_cleanup_recovers_canceled_join_before_storage_retirement() {
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let cell = cell(&path, cut);
            let slot = super::super::CredentialSlot {
                source_jobs: super::super::SourceRegistry::new(cell.clone()),
                files: cell.clone(),
                version: "v1".into(),
                held: AtomicBool::new(false),
                consumer_certificate: std::sync::OnceLock::new(),
                consumer_sources: std::sync::OnceLock::new(),
                consumer_held: AtomicBool::new(false),
                consumer_clock_held: AtomicBool::new(false),
                consumer_preparation_held: AtomicBool::new(false),
            };
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = slot
                .source_jobs
                .claim()
                .unwrap()
                .prepare(
                    environment.prepare_builder().unwrap(),
                    endpoint,
                    Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                )
                .unwrap();
            let (entered_tx, entered_rx) = mpsc::sync_channel(1);
            let (release_tx, release_rx) = mpsc::channel();
            jobs.pause_for_control(false, entered_tx, release_rx);
            jobs.start().unwrap();
            let end = Instant::now() + Duration::from_secs(2);
            while !jobs.process().control_published()
                && jobs.process().first_error().is_none()
                && Instant::now() < end
            {
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            let clock = jobs.process().receive_clock();
            let stopped = slot.stop_source_jobs(); // Root does this before its first await.
            let mut joining = Box::pin(slot.join_source_jobs());
            let pending = std::future::poll_fn(|cx| {
                std::task::Poll::Ready(std::future::Future::poll(joining.as_mut(), cx).is_pending())
            })
            .await;
            drop(joining);
            let paused = entered_rx.recv_timeout(Duration::from_secs(2));
            let refused_close = slot.close();
            let retained = cell.borrower.lock().unwrap().is_some()
                && cell.files.lock().unwrap().is_some()
                && !cell.is_closed();
            let incomplete = !slot.cleanup_joined();
            let released = release_tx.send(()); // Always consume actual handles before assertions.
            let joined = slot.join_source_jobs().await;
            let before_storage_close = slot.cleanup_joined();
            let closed = slot.close();
            assert!(
                clock.is_ok() && stopped.is_ok() && pending && paused.is_ok() && released.is_ok()
            );
            assert_eq!(
                refused_close.unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
            assert!(
                retained && incomplete && !before_storage_close && joined.is_ok() && closed.is_ok()
            );
            assert!(
                matches!(jobs.process().joined_status(),Some(Some(value)) if value.code()==Some(1))
            );
            assert!(slot.cleanup_joined() && cell.is_closed());
        });
        println!("mailbox root credential drain witness: incomplete typed slot stops actual source/key before wait; canceled join retains real native loan/storage, direct close refuses despite source1; recovery consumes both native handles before actual key closes, no successful Call/Node proof");
    }

    #[test]
    fn terminal_root_credential_cleanup_retains_panic_failure_after_actual_handle_and_storage_drain(
    ) {
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let cell = cell(&path, cut);
            let slot = super::super::CredentialSlot {
                source_jobs: super::super::SourceRegistry::new(cell.clone()),
                files: cell.clone(),
                version: "v1".into(),
                held: AtomicBool::new(false),
                consumer_certificate: std::sync::OnceLock::new(),
                consumer_sources: std::sync::OnceLock::new(),
                consumer_held: AtomicBool::new(false),
                consumer_clock_held: AtomicBool::new(false),
                consumer_preparation_held: AtomicBool::new(false),
            };
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = slot
                .source_jobs
                .claim()
                .unwrap()
                .prepare(
                    environment.prepare_builder().unwrap(),
                    endpoint,
                    Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                )
                .unwrap();
            jobs.process().panic_after_publish_for_control();
            jobs.start().unwrap();
            jobs.wait_native_for_control().await.unwrap_err();
            let first = slot.join_source_jobs().await.unwrap_err();
            let closed = slot.close().unwrap_err();
            let repeated = slot.join_source_jobs().await.unwrap_err();
            let retained = closed
                .get_ref()
                .and_then(|error| error.downcast_ref::<Arc<std::io::Error>>())
                .unwrap();
            assert!(Arc::ptr_eq(&first, retained) && Arc::ptr_eq(&first, &repeated));
            assert!(
                slot.cleanup_joined() && cell.is_closed() && cell.files.lock().unwrap().is_none()
            );
            assert!(
                matches!(jobs.process().joined_status(),Some(Some(value)) if value.code()==Some(1))
            );
            assert!(cell.uncertain.load(Ordering::Acquire));
        });
    }

    #[test]
    fn source_start_observer_returns_after_actual_publication_with_native_loan_still_held() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, key, jobs, _pair) =
                source_start_fixture(Instant::now() + Duration::from_secs(5));
            assert_eq!(
                jobs.wait_start().await.unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
            jobs.start().unwrap();
            let started = jobs.wait_start().await;
            let repeated = jobs.wait_start().await;
            let loan_held = key.borrower.lock().unwrap().is_some();
            let before_wait = jobs.process().joined_status();
            let clock = jobs.process().receive_clock(); // Startup observer did not consume clock.
            let cleanup = jobs.cleanup().await;
            let status = jobs.process().joined_status();
            let closed = key.close();
            assert!(started.is_ok() && repeated.is_ok() && loan_held && before_wait.is_none());
            assert!(clock.is_ok() && cleanup.is_ok() && closed.is_ok());
            assert!(matches!(status,Some(Some(value)) if value.code()==Some(1)));
        });
        println!("mailbox source startup witness: actual fixed Child/control publication acknowledged while same native thread/key loan remain held; observer is repeatable DATA, separate actual source clock still unread until consumed once; EOF/direct wait/native join before key close, no Call/Node/grant proof");
    }

    fn source_start_fixture(
        cut: Instant,
    ) -> (
        Fixture,
        Arc<CredentialCell>,
        Arc<super::super::mailbox_source_jobs::MailboxSourceJobs>,
        Arc<crate::node::host_admission::MailboxChannel>,
    ) {
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let (fixture, path) = setup();
        let key = cell(&path, cut);
        let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
        let (endpoint, pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
        let jobs = super::super::mailbox_source_jobs::MailboxSourceJobs::prepare(
            environment.prepare_builder().unwrap(),
            endpoint,
            Arc::new(WorkerSources::open_consumer(cut).unwrap()),
            key.clone(),
        )
        .unwrap();
        (fixture, key, jobs, pair)
    }

    #[test]
    fn source_start_canceled_observer_keeps_original_native_job_and_publication_outcome() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, key, jobs, _pair) =
                source_start_fixture(Instant::now() + Duration::from_secs(5));
            let (entered_tx, entered_rx) = mpsc::sync_channel(1);
            let (release_tx, release_rx) = mpsc::channel();
            jobs.pause_for_control(true, entered_tx, release_rx);
            jobs.start().unwrap();
            let paused = entered_rx.recv_timeout(Duration::from_secs(2));
            let mut observer = Box::pin(jobs.wait_start());
            let pending = std::future::poll_fn(|cx| {
                std::task::Poll::Ready(
                    std::future::Future::poll(observer.as_mut(), cx).is_pending(),
                )
            })
            .await;
            drop(observer);
            let held = key.borrower.lock().unwrap().is_some()
                && jobs.process().startup_outcome().is_none();
            let duplicate = jobs.start();
            let released = release_tx.send(()); // Release before assertions/cleanup.
            let recovered = jobs.wait_start().await;
            let clock = jobs.process().receive_clock();
            let cleanup = jobs.cleanup().await;
            let closed = key.close();
            assert!(paused.is_ok() && pending && held && duplicate.is_err() && released.is_ok());
            assert!(recovered.is_ok() && clock.is_ok() && cleanup.is_ok() && closed.is_ok());
        });
    }

    #[test]
    fn source_start_observer_keeps_first_native_preparation_or_start_refusal() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            for before_process in [false, true] {
                let (_fixture, key, jobs, _pair) =
                    source_start_fixture(Instant::now() + Duration::from_secs(5));
                if before_process {
                    key.stop();
                } else {
                    jobs.process().stop().unwrap();
                }
                jobs.start().unwrap();
                let first = jobs.wait_start().await.unwrap_err();
                let again = jobs.wait_start().await.unwrap_err();
                let cleanup = jobs.cleanup().await.unwrap_err();
                let closed = key.close();
                assert!(Arc::ptr_eq(&first, &again) && Arc::ptr_eq(&first, &cleanup));
                assert!(matches!(jobs.process().joined_status(), Some(None)) && closed.is_ok());
                assert_eq!(jobs.process().startup_outcome().is_none(), before_process);
            }
        });
    }

    #[test]
    fn source_start_observer_uses_first_actual_cut_and_preserves_timeout_before_late_native_start()
    {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let cut = Instant::now() + Duration::from_secs(1);
            let (_fixture, key, jobs, _pair) = source_start_fixture(cut);
            let (entered_tx, entered_rx) = mpsc::sync_channel(1);
            let (release_tx, release_rx) = mpsc::channel();
            jobs.pause_for_control(true, entered_tx, release_rx);
            jobs.start().unwrap();
            let paused = entered_rx.recv_timeout(Duration::from_secs(2));
            tokio::time::sleep_until(tokio::time::Instant::from_std(
                cut + Duration::from_millis(1),
            ))
            .await;
            let first = jobs.wait_start().await.unwrap_err();
            let held =
                key.borrower.lock().unwrap().is_some() && !key.is_closed() && key.is_closing();
            let released = release_tx.send(()); // Late native start must observe original stop/cut.
            let cleanup = jobs.cleanup().await.unwrap_err();
            let again = jobs.wait_start().await.unwrap_err();
            let closed = key.close();
            assert!(paused.is_ok() && held && released.is_ok() && closed.is_ok());
            assert_eq!(first.kind(), std::io::ErrorKind::TimedOut);
            assert!(Arc::ptr_eq(&first, &cleanup) && Arc::ptr_eq(&first, &again));
            assert!(matches!(jobs.process().joined_status(), Some(None)));
        });
    }

    #[test]
    fn consumer_bindings_require_actual_original_guards_and_retained_job_before_current_start_checks(
    ) {
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture,path) = setup();
            let cut = Instant::now()+Duration::from_secs(5);
            let key = cell(&path,cut);
            let foreign_key = cell(&path,cut); // Same actual path/bytes/version/cut, different original cell.
            let registry = super::super::SourceRegistry::new(key.clone());
            let foreign_registry = super::super::SourceRegistry::new(foreign_key.clone());
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let foreign_environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let files = Arc::new(WorkerSources::open_consumer(cut).unwrap());
            let foreign_files = Arc::new(WorkerSources::open_consumer(cut).unwrap());
            let (endpoint,_pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let (foreign_endpoint,_foreign_pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = registry.claim().unwrap().prepare(environment.prepare_builder().unwrap(),endpoint.clone(),files.clone()).unwrap();
            let foreign_jobs = foreign_registry.claim().unwrap().prepare(foreign_environment.prepare_builder().unwrap(),foreign_endpoint.clone(),foreign_files.clone()).unwrap();
            assert!(registry.check_key(&key).is_ok() && registry.check_key(&foreign_key).is_err());
            assert!(registry.check_actual(&key,&jobs).is_ok());
            assert!(registry.check_actual(&foreign_key,&jobs).is_err() && registry.check_actual(&key,&foreign_jobs).is_err());
            assert!(jobs.check_bindings(&environment,&endpoint,&files,&key).is_ok());
            assert!(jobs.check_bindings(&foreign_environment,&endpoint,&files,&key).is_err());
            assert!(jobs.check_bindings(&environment,&foreign_endpoint,&files,&key).is_err());
            assert!(jobs.check_bindings(&environment,&endpoint,&foreign_files,&key).is_err());
            assert!(jobs.check_bindings(&environment,&endpoint,&files,&foreign_key).is_err());
            assert_eq!(jobs.process().check_started().unwrap_err().kind(),std::io::ErrorKind::WouldBlock);
            jobs.start().unwrap();
            let startup = jobs.wait_start().await;
            let actual_bindings = jobs.check_bindings(&environment,&endpoint,&files,&key);
            let current = jobs.process().check_started();
            let loan_held = key.borrower.lock().unwrap().is_some();
            let clock = jobs.process().receive_clock();
            let cleanup = registry.cleanup().await;
            let foreign_cleanup = foreign_registry.cleanup().await;
            let refused_after_close = registry.check_actual(&key,&jobs).is_err()
                && jobs.check_bindings(&environment,&endpoint,&files,&key).is_err()
                && jobs.process().check_started().is_err();
            let key_close = key.close();
            let foreign_key_close = foreign_key.close();
            assert!(startup.is_ok() && actual_bindings.is_ok() && current.is_ok() && loan_held && clock.is_ok());
            assert!(cleanup.is_ok() && foreign_cleanup.is_ok() && refused_after_close && key_close.is_ok() && foreign_key_close.is_ok());
            assert!(matches!(jobs.process().joined_status(),Some(Some(status)) if status.code()==Some(1)));
            assert!(matches!(foreign_jobs.process().joined_status(),Some(None)));
        });
        println!("mailbox consumer binding witness: equal path/bytes/version/cut cannot substitute another actual key cell; foreign environment/pair/source guard/job refuse, original checks pass before and after actual startup while native key loan held; clock/EOF/source1/native joins before storage close, all current checks refuse after cleanup; no original prepared Call factory proof");
    }

    #[test]
    fn source_clock_job_receives_actual_event_once_and_retains_receipt_without_source_use() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture,key,jobs,_pair) = source_start_fixture(Instant::now()+Duration::from_secs(5));
            jobs.start().unwrap(); jobs.wait_start().await.unwrap();
            assert_eq!(jobs.wait_clock().await.unwrap_err().kind(),std::io::ErrorKind::WouldBlock);
            jobs.start_clock().unwrap();
            let duplicate = jobs.start_clock();
            let received = jobs.wait_clock().await;
            let retained = jobs.check_clock();
            let receipt = jobs.process().clock_received();
            let loan_held = key.borrower.lock().unwrap().is_some();
            let duplicate_read = jobs.process().receive_clock();
            let cleanup = jobs.cleanup().await;
            let joined = jobs.cleanup_joined();
            let late = jobs.start_clock();
            let closed = key.close();
            assert!(duplicate.is_err() && received.is_ok() && retained.is_ok() && receipt.is_some() && loan_held);
            assert!(duplicate_read.is_err() && cleanup.is_ok() && joined && late.is_err() && closed.is_ok());
            assert!(matches!(jobs.process().joined_status(),Some(Some(status)) if status.code()==Some(1)));
        });
    }

    #[test]
    fn source_clock_job_canceled_observer_keeps_storage_until_last_actual_reader_joins() {
        use crate::node::host_admission::{MailboxSourceEndpoint, MailboxSourceEnvironment};
        use crate::node::mailbox::host::startup::sources::files::WorkerSources;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, path) = setup();
            let cut = Instant::now() + Duration::from_secs(5);
            let key = cell(&path, cut);
            let slot = super::super::CredentialSlot {
                source_jobs: super::super::SourceRegistry::new(key.clone()),
                files: key.clone(),
                version: "v1".into(),
                held: AtomicBool::new(false),
                consumer_held: AtomicBool::new(false),
                consumer_clock_held: AtomicBool::new(false),
                consumer_preparation_held: AtomicBool::new(false),
                consumer_certificate: std::sync::OnceLock::new(),
                consumer_sources: std::sync::OnceLock::new(),
            };
            let environment = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint, _pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs = slot
                .source_jobs
                .claim()
                .unwrap()
                .prepare(
                    environment.prepare_builder().unwrap(),
                    endpoint,
                    Arc::new(WorkerSources::open_consumer(cut).unwrap()),
                )
                .unwrap();
            jobs.start().unwrap();
            jobs.wait_start().await.unwrap();
            let (entered_tx, entered_rx) = mpsc::sync_channel(1);
            let (release_tx, release_rx) = mpsc::channel();
            jobs.pause_clock_for_control(entered_tx, release_rx);
            jobs.start_clock().unwrap();
            let paused = entered_rx.recv_timeout(Duration::from_secs(2));
            let mut observing = Box::pin(jobs.wait_clock());
            let pending = std::future::poll_fn(|cx| {
                std::task::Poll::Ready(
                    std::future::Future::poll(observing.as_mut(), cx).is_pending(),
                )
            })
            .await;
            drop(observing);
            let clock_not_joined =
                jobs.check_clock().is_err() && jobs.process().clock_received().is_some();
            let mut cleanup = Box::pin(slot.join_source_jobs());
            let first_poll = std::future::poll_fn(|cx| {
                std::task::Poll::Ready(std::future::Future::poll(cleanup.as_mut(), cx))
            })
            .await;
            let cleanup_pending = first_poll.is_pending();
            let mut completed = match first_poll {
                std::task::Poll::Ready(result) => Some(result),
                std::task::Poll::Pending => None,
            };
            let until = Instant::now() + Duration::from_secs(2);
            // Consume start/drain handles and reach only the paused clock wait.
            let still_pending = loop {
                if completed.is_some() {
                    break false;
                }
                let poll = std::future::poll_fn(|cx| {
                    std::task::Poll::Ready(std::future::Future::poll(cleanup.as_mut(), cx))
                })
                .await;
                if let std::task::Poll::Ready(result) = poll {
                    completed = Some(result);
                    break false;
                }
                if jobs.source_and_drain_joined_for_control() || Instant::now() >= until {
                    break true;
                }
                tokio::time::sleep(Duration::from_millis(2)).await;
            };
            let source_joined = jobs.source_and_drain_joined_for_control();
            let close = slot.close();
            let held = key.files.lock().unwrap().is_some() && !key.is_closed();
            let loan_returned = key.borrower.lock().unwrap().is_none();
            let released = release_tx.send(()); // Always release before assertions.
            let recovered = match completed {
                Some(result) => result,
                None => cleanup.await,
            };
            let event = jobs.wait_clock().await;
            let closed = slot.close();
            assert!(
                paused.is_ok()
                    && pending
                    && clock_not_joined
                    && cleanup_pending
                    && still_pending
                    && released.is_ok()
            );
            assert!(source_joined && held && loan_returned);
            assert_eq!(close.unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
            assert!(recovered.is_ok() && event.is_ok() && closed.is_ok() && slot.cleanup_joined());
        });
        println!("mailbox source clock join witness: actual literal read/receipt while native reader paused; observer canceled, actual source1/start/drain handles joined and key loan returned; clock reader still prevents original storage close. Release/actual clock join then key close, no clock flag/exit substitutes for native consumption; typed physical slot, no original Call proof");
    }

    #[test]
    fn source_clock_job_preserves_first_actual_panic_before_later_stop_fault_and_native_joins() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture,key,jobs,_pair) = source_start_fixture(Instant::now()+Duration::from_secs(5));
            jobs.start().unwrap(); jobs.wait_start().await.unwrap();
            jobs.panic_clock_for_control(); jobs.start_clock().unwrap();
            let first = jobs.wait_clock().await.unwrap_err();
            jobs.process().poison_stop_for_control(); // Later actual fault cannot replace the clock panic.
            let cleanup = jobs.cleanup().await.unwrap_err();
            let repeated = jobs.wait_clock().await.unwrap_err();
            let closed = key.close();
            assert!(first.to_string().contains("clock operation panicked"));
            assert!(Arc::ptr_eq(&first,&cleanup) && Arc::ptr_eq(&first,&repeated));
            assert!(jobs.cleanup_joined() && jobs.process().clock_received().is_some() && closed.is_ok());
            assert!(!key.uncertain.load(Ordering::Acquire)); // Clock actor never borrowed the key loan.
            assert!(matches!(jobs.process().joined_status(),Some(Some(status)) if status.code()==Some(1)));
        });
    }

    #[test]
    fn source_preparation_lifetime_requires_actual_joined_clock_and_keeps_original_cut() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let cut = Instant::now() + Duration::from_secs(3);
            let (_fixture, key, jobs, _pair) = source_start_fixture(cut);
            jobs.start().unwrap();
            jobs.wait_start().await.unwrap();
            let before_clock = jobs.remaining_lifetime_ms();
            jobs.start_clock().unwrap();
            jobs.wait_clock().await.unwrap();
            let before = Instant::now();
            let first = jobs.remaining_lifetime_ms().unwrap();
            let after = Instant::now();
            tokio::time::sleep(Duration::from_millis(5)).await;
            let later = jobs.remaining_lifetime_ms().unwrap();
            let same_cut = jobs.process().deadline() == cut;
            let cleanup = jobs.cleanup().await;
            let closed = key.close();
            assert_eq!(
                before_clock.unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
            assert!(first <= cut.saturating_duration_since(before).as_millis() as u64);
            assert!(first >= cut.saturating_duration_since(after).as_millis() as u64);
            assert!(later < first && same_cut && cleanup.is_ok() && closed.is_ok());
        });
        println!("mailbox preparation lifetime witness: no lifetime from startup/flag before actual clock-reader join; floor lies within observed original-cut interval and shrinks after delay, no caller/replacement cut, no control write or use grant");
    }

    #[test]
    fn source_preparation_lifetime_caps_data_and_refuses_original_cut_expiry() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            for seconds in [40, 1] {
                let cut = Instant::now() + Duration::from_secs(seconds);
                let (_fixture, key, jobs, _pair) = source_start_fixture(cut);
                jobs.start().unwrap();
                jobs.wait_start().await.unwrap();
                jobs.start_clock().unwrap();
                jobs.wait_clock().await.unwrap();
                let value = jobs.remaining_lifetime_ms().unwrap();
                let expired = if seconds == 1 {
                    tokio::time::sleep_until(tokio::time::Instant::from_std(
                        cut + Duration::from_millis(1),
                    ))
                    .await;
                    Some(jobs.remaining_lifetime_ms().unwrap_err())
                } else {
                    None
                };
                let cleanup = jobs.cleanup().await;
                let closed = key.close();
                if seconds == 40 {
                    assert_eq!(value, 30000);
                    assert!(cleanup.is_ok());
                } else {
                    assert!((1..=1000).contains(&value));
                    assert_eq!(expired.unwrap().kind(), std::io::ErrorKind::TimedOut);
                    assert!(cleanup.is_ok()); // DATA expiry does not forbid actual cleanup.
                }
                assert!(
                    closed.is_ok() && jobs.cleanup_joined() && jobs.process().deadline() == cut
                );
            }
        });
    }

    fn preparation_writer_data() -> super::super::mailbox_consumer::preparation::PreparationData {
        let call: crate::MailboxStartupCallData = serde_json::from_value(serde_json::json!({
            "protocol":5,"kind":"guest_mailbox_call","scope_id":"physical_writer_control",
            "sequence":1,"work":"target/physical-writer/attempts/call-1","request_bytes":1,
            "output_tokens":1,"request_sha256":"a".repeat(64),"input_sha256":"b".repeat(64)
        }))
        .unwrap();
        super::super::mailbox_consumer::preparation::PreparationData::capture(
            "target/physical-writer/provider.json",
            4313,
            &call,
        )
        .unwrap()
    }

    #[test]
    fn source_preparation_writer_sends_once_after_actual_clock_and_claim_drop_cannot_reissue() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            for abandon in [false, true] {
                let (_fixture, key, jobs, _pair) = source_start_fixture(Instant::now()+Duration::from_secs(5));
                jobs.start().unwrap(); jobs.wait_start().await.unwrap();
                assert!(jobs.claim_preparation().is_err()); // Actual clock not consumed.
                assert!(!jobs.process().preparation_written());
                jobs.start_clock().unwrap(); jobs.wait_clock().await.unwrap();
                let claim = jobs.claim_preparation().unwrap();
                assert!(jobs.claim_preparation().is_err());
                if abandon {
                    drop(claim); // Same shape as canceled SQL before native registration.
                    assert!(jobs.claim_preparation().is_err());
                    assert_eq!(jobs.wait_preparation().await.unwrap_err().kind(), io::ErrorKind::WouldBlock);
                } else {
                    claim.start(preparation_writer_data()).unwrap();
                    jobs.wait_preparation().await.unwrap();
                    jobs.wait_preparation().await.unwrap();
                    assert!(jobs.process().preparation_written());
                }
                let cleanup = jobs.cleanup().await;
                let closed = key.close();
                assert!(cleanup.is_ok() && jobs.cleanup_joined() && closed.is_ok());
                assert!(jobs.claim_preparation().is_err());
                assert!(matches!(jobs.process().joined_status(),Some(Some(status)) if status.code()==Some(1)));
            }
        });
        println!("mailbox preparation writer witness: actual clock precedes fixed once write on original source control; abandoned claim and duplicate cannot reissue. Source waits for separately owned eight leases; EOF/source1/native joins then storage close, no original Call/SQL/Ready/grant proof");
    }

    #[test]
    fn source_preparation_writer_canceled_observer_retains_last_native_handle_before_storage_close()
    {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture,path) = setup(); let cut=Instant::now()+Duration::from_secs(3);
            let key=cell(&path,cut);
            let slot=super::super::CredentialSlot {
                source_jobs:super::super::SourceRegistry::new(key.clone()),files:key.clone(),version:"v1".into(),
                held:AtomicBool::new(false),consumer_held:AtomicBool::new(false),consumer_clock_held:AtomicBool::new(false),
                consumer_preparation_held:AtomicBool::new(false),consumer_certificate:std::sync::OnceLock::new(),consumer_sources:std::sync::OnceLock::new(),
            };
            let environment=Arc::new(crate::node::host_admission::MailboxSourceEnvironment::open(cut).unwrap());
            let (endpoint,_pair)=crate::node::host_admission::MailboxSourceEndpoint::physical_for_control(cut).unwrap();
            let jobs=slot.source_jobs.claim().unwrap().prepare(environment.prepare_builder().unwrap(),endpoint,
                Arc::new(crate::node::mailbox::host::startup::sources::files::WorkerSources::open_consumer(cut).unwrap())).unwrap();
            jobs.start().unwrap(); jobs.wait_start().await.unwrap(); jobs.start_clock().unwrap(); jobs.wait_clock().await.unwrap();
            let (entered_tx,entered_rx)=mpsc::sync_channel(1); let (release_tx,release_rx)=mpsc::channel();
            jobs.pause_preparation_for_control(false,entered_tx,release_rx);
            jobs.claim_preparation().unwrap().start(preparation_writer_data()).unwrap();
            let paused=entered_rx.recv_timeout(Duration::from_secs(2));
            let mut observer=Box::pin(jobs.wait_preparation());
            let pending=std::future::poll_fn(|cx| std::task::Poll::Ready(std::future::Future::poll(observer.as_mut(),cx).is_pending())).await;
            drop(observer);
            let wrote=jobs.process().preparation_written();
            let mut cleanup=Box::pin(slot.join_source_jobs());
            // Preparation advances the real source to lease-input receive on another
            // pipe. With no leases, it exits at its same original source cut.
            let until=cut+Duration::from_millis(200);
            let mut early=None;
            loop {
                let poll=std::future::poll_fn(|cx| std::task::Poll::Ready(std::future::Future::poll(cleanup.as_mut(),cx))).await;
                if let std::task::Poll::Ready(result)=poll { early=Some(result); break; }
                if jobs.source_and_drain_joined_for_control() || Instant::now()>=until { break; }
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            let source_joined=jobs.source_and_drain_joined_for_control();
            let close=slot.close();
            let retained=key.files.lock().unwrap().is_some() && !key.is_closed();
            let loan_returned=key.borrower.lock().unwrap().is_none();
            let cleanup_pending=early.is_none();
            let release=release_tx.send(()); // Always unblock actual handle before assertions.
            let result=match early {Some(result)=>result,None=>cleanup.await};
            let writer=jobs.wait_preparation().await;
            let closed=slot.close();
            assert!(paused.is_ok() && pending && wrote && release.is_ok() && cleanup_pending);
            assert!(source_joined && retained && loan_returned, "source_joined={source_joined} storage_held={retained} loan_returned={loan_returned}");
            assert_eq!(close.unwrap_err().kind(),io::ErrorKind::WouldBlock);
            assert!(result.is_ok() && writer.is_ok() && closed.is_ok() && slot.cleanup_joined());
        });
        println!("mailbox preparation join witness: canceled observer retains actual writer after complete physical write/current checks; source/start/drain/clock join and key loan return do not close storage until writer release/exact join. No Ready, received-lease or source-use proof");
    }

    #[test]
    fn source_preparation_writer_expiry_before_native_write_keeps_cut_and_first_error() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let cut = Instant::now() + Duration::from_secs(1);
            let (_fixture, key, jobs, _pair) = source_start_fixture(cut);
            jobs.start().unwrap();
            jobs.wait_start().await.unwrap();
            jobs.start_clock().unwrap();
            jobs.wait_clock().await.unwrap();
            let (entered_tx, entered_rx) = mpsc::sync_channel(1);
            let (release_tx, release_rx) = mpsc::channel();
            jobs.pause_preparation_for_control(true, entered_tx, release_rx);
            jobs.claim_preparation()
                .unwrap()
                .start(preparation_writer_data())
                .unwrap();
            let paused = entered_rx.recv_timeout(Duration::from_secs(2));
            tokio::time::sleep_until(tokio::time::Instant::from_std(
                cut + Duration::from_millis(1),
            ))
            .await;
            let release = release_tx.send(());
            let first = jobs.wait_preparation().await.unwrap_err();
            let cleanup = jobs.cleanup().await.unwrap_err();
            let again = jobs.wait_preparation().await.unwrap_err();
            let closed = key.close();
            assert!(paused.is_ok() && release.is_ok() && !jobs.process().preparation_written());
            assert!(Arc::ptr_eq(&first, &cleanup) && Arc::ptr_eq(&first, &again));
            assert!(jobs.cleanup_joined() && closed.is_ok() && jobs.process().deadline() == cut);
            assert!(jobs.claim_preparation().is_err());
        });
    }

    #[test]
    fn source_preparation_writer_preserves_first_panic_before_later_stop_fault_and_joins() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (_fixture, key, jobs, _pair) =
                source_start_fixture(Instant::now() + Duration::from_secs(5));
            jobs.start().unwrap();
            jobs.wait_start().await.unwrap();
            jobs.start_clock().unwrap();
            jobs.wait_clock().await.unwrap();
            jobs.panic_preparation_for_control();
            jobs.claim_preparation()
                .unwrap()
                .start(preparation_writer_data())
                .unwrap();
            let first = jobs.wait_preparation().await.unwrap_err();
            jobs.process().poison_stop_for_control();
            let cleanup = jobs.cleanup().await.unwrap_err();
            let again = jobs.wait_preparation().await.unwrap_err();
            let closed = key.close();
            assert!(first.to_string().contains("preparation operation panicked"));
            assert!(Arc::ptr_eq(&first, &cleanup) && Arc::ptr_eq(&first, &again));
            assert!(
                jobs.process().preparation_written() && jobs.cleanup_joined() && closed.is_ok()
            );
            assert!(!key.uncertain.load(Ordering::Acquire));
        });
    }

    #[test]
    fn terminal_active_key_loan_allows_independent_current_metadata_checks() {
        let (_fixture, path) = setup();
        let cell = cell(&path, Instant::now() + Duration::from_secs(5));
        std::thread::scope(|scope| {
            let (ready_tx, ready_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let (entered_tx, entered_rx) = mpsc::channel();
            let (checked_tx, checked_rx) = mpsc::channel();
            let native = cell.clone();
            let borrower = scope.spawn(move || {
                let guard = native.borrow().unwrap();
                ready_tx.send(()).unwrap();
                release_rx.recv_timeout(Duration::from_secs(2)).unwrap();
                guard.check().unwrap();
            });
            ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            let current = cell.clone();
            let checker = scope.spawn(move || {
                entered_tx.send(()).unwrap();
                checked_tx.send(current.check().is_ok()).unwrap();
            });
            entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            let observed = checked_rx.recv_timeout(Duration::from_millis(200));
            release_tx.send(()).unwrap();
            borrower.join().unwrap();
            checker.join().unwrap();
            assert!(
                matches!(observed, Ok(true)),
                "current key check waited for native loan release: {observed:?}"
            );
        });
        cell.close().unwrap();
    }

    #[test]
    fn terminal_key_stdin_has_exact_bounded_bytes_once_and_same_thread_close_refuses() {
        use std::io::Read;
        let (fixture, path) = setup();
        let value = "A".repeat(512);
        fs::write(
            fixture.join("credential.json"),
            serde_json::to_vec(&serde_json::json!({
                "version":"v1", "kind":"api-key", "value":value,
            }))
            .unwrap(),
        )
        .unwrap();
        let cell = cell(&path, Instant::now() + Duration::from_secs(5));
        let loan = cell.prepare_stdin().unwrap();
        loan.check().unwrap();
        cell.check().unwrap(); // Current metadata must not wait for this loan.
        let mut reader = &loan.reader;
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap(); // Exact EOF also proves writer close.
        let expected = [
            b"header = \"Authorization: Bearer ".as_slice(),
            value.as_bytes(),
            b"\"\n".as_slice(),
        ]
        .concat();
        assert_eq!(bytes, expected);
        assert!(bytes.len() < 1024);
        assert!(matches!(
            cell.prepare_stdin(),
            Err(MailboxHostError::CredentialInputsClaimed)
        ));
        loan.check().unwrap(); // Duplicate attempt cannot cancel the original.
        assert_eq!(cell.close().unwrap_err().kind(), io::ErrorKind::WouldBlock);
        assert!(cell.is_closing() && !cell.is_closed());
        assert!(matches!(
            loan.check(),
            Err(MailboxHostError::CredentialInputsClosed)
        ));
        drop(loan);
        cell.close().unwrap();
        assert!(cell.is_closed() && cell.files.lock().unwrap().is_none());
    }

    #[test]
    fn terminal_key_stop_keeps_native_loan_and_storage_until_later_close() {
        let (_fixture, path) = setup();
        let cell = cell(&path, Instant::now() + Duration::from_secs(5));
        std::thread::scope(|scope| {
            let (ready_tx, ready_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let (closing_tx, closing_rx) = mpsc::channel();
            let (closed_tx, closed_rx) = mpsc::channel();
            let native_cell = cell.clone();
            let native = scope.spawn(move || {
                let loan = native_cell.prepare_stdin().unwrap();
                ready_tx.send(()).unwrap();
                if release_rx.recv_timeout(Duration::from_secs(2)).is_err() {
                    return false; // Always return the actual loan on a red run.
                }
                loan.check().is_err()
                    && loan.borrowed.file.as_ref().unwrap().check().is_ok()
                    && rustix::io::fcntl_getfd(&loan.reader).is_ok()
            });
            let ready = ready_rx.recv_timeout(Duration::from_secs(2)).is_ok();
            cell.stop();
            cell.stop(); // Idempotent; neither operation waits for the loan.
            let retained = ready
                && !native.is_finished()
                && cell.is_closing()
                && !cell.is_closed()
                && cell.files.lock().unwrap().is_some()
                && cell.borrower.lock().unwrap().is_some()
                && cell.check().is_err();
            let closing_cell = cell.clone();
            let closer = scope.spawn(move || {
                closing_tx.send(()).unwrap();
                let result = closing_cell.close();
                closed_tx.send(()).unwrap();
                result
            });
            let entered = closing_rx.recv_timeout(Duration::from_secs(2)).is_ok();
            let waits = closed_rx.recv_timeout(Duration::from_millis(20)).is_err()
                && !cell.is_closed()
                && cell.files.lock().unwrap().is_some();
            // Release and join both actual threads before any assertion.
            let _ = release_tx.send(());
            let native_result = native.join();
            let close_result = closer.join();
            assert!(retained, "stop retired or waited for an actual native loan");
            assert!(entered && waits, "close must wait for actual loan return");
            assert!(
                matches!(native_result, Ok(true)),
                "held native file/stdin retired before cleanup"
            );
            assert!(matches!(close_result, Ok(Ok(()))));
            assert!(cell.is_closed() && cell.files.lock().unwrap().is_none());
        });
        println!("mailbox key-stop witness: stop returns with actual native key/stdin loan and stored file held, current use refused; separate close waits then consumes storage after actual loan return and both thread joins; no source Child/Node/grant/zeroization proof");
    }

    #[test]
    fn terminal_key_stdin_closing_waits_for_actual_loan_and_closes_storage_after_return() {
        let (_fixture, path) = setup();
        let cell = cell(&path, Instant::now() + Duration::from_secs(5));
        std::thread::scope(|scope| {
            let (ready_tx, ready_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let (closed_tx, closed_rx) = mpsc::channel();
            let native = cell.clone();
            let borrower = scope.spawn(move || {
                let loan = native.prepare_stdin().unwrap();
                ready_tx.send(()).unwrap();
                release_rx.recv_timeout(Duration::from_secs(2)).unwrap();
                assert!(matches!(
                    loan.check(),
                    Err(MailboxHostError::CredentialInputsClosed)
                ));
                loan.borrowed.file.as_ref().unwrap().check().unwrap();
            });
            ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            let closing = cell.clone();
            let closer = scope.spawn(move || {
                let result = closing.close();
                closed_tx.send(()).unwrap();
                result
            });
            let cut = Instant::now() + Duration::from_secs(2);
            while !cell.is_closing() {
                assert!(Instant::now() < cut);
                thread::yield_now();
            }
            assert!(!cell.is_closed());
            assert!(matches!(
                closed_rx.try_recv(),
                Err(mpsc::TryRecvError::Empty)
            ));
            release_tx.send(()).unwrap();
            borrower.join().unwrap();
            closer.join().unwrap().unwrap();
            closed_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        });
        assert!(cell.is_closed() && cell.files.lock().unwrap().is_none());
    }

    #[test]
    fn terminal_key_stdin_rechecks_first_cut_without_reissuing_material() {
        let (_fixture, path) = setup();
        let cut = Instant::now() + Duration::from_millis(250);
        let cell = cell(&path, cut);
        let loan = cell.prepare_stdin().unwrap();
        thread::sleep(cut.saturating_duration_since(Instant::now()) + Duration::from_millis(1));
        assert!(matches!(loan.check(), Err(MailboxHostError::Source(_))));
        assert!(matches!(
            cell.prepare_stdin(),
            Err(MailboxHostError::CredentialInputsClaimed)
        ));
        drop(loan);
        cell.close().unwrap();
    }

    #[test]
    fn terminal_key_cell_consumes_actual_storage_after_mutex_poison() {
        let (_fixture, path) = setup();
        let cell = cell(&path, Instant::now() + Duration::from_secs(5));
        let held = cell.clone();
        let panicking = thread::spawn(move || {
            let _storage = held.files.lock().unwrap();
            panic!("controlled actual storage mutex poison");
        });
        assert!(panicking.join().is_err());
        assert!(matches!(
            cell.check(),
            Err(MailboxHostError::CredentialInputsIncomplete)
        ));
        assert!(cell.close().is_err());
        assert!(cell.is_closed());
        assert!(cell
            .files
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_none());
        assert!(cell.close().is_err());
    }

    #[test]
    fn original_credential_cell_closes_real_file_even_after_bookkeeping_poison() {
        let (_fixture, path) = setup();
        for poison in [false, true] {
            let cell = cell(&path, Instant::now() + Duration::from_secs(5));
            cell.check().unwrap();
            if poison {
                let held = cell.clone();
                let thread = std::thread::spawn(move || {
                    let _borrow = held.borrow().unwrap();
                    panic!("controlled credential bookkeeping poison");
                });
                assert!(thread.join().is_err());
            }
            assert_eq!(cell.close().is_err(), poison);
            assert!(cell.is_closed());
            assert!(cell
                .files
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_none());
            assert!(matches!(
                cell.check(),
                Err(MailboxHostError::CredentialInputsClosed)
            ));
            assert_eq!(cell.close().is_err(), poison);
        }
        println!("mailbox credential close witness: actual private file cell dropped once on normal and poisoned cleanup; native borrower panic joined before poisoned storage consumption, original poison stays error. No original Node/Call/factory/provider/refund/zeroization proof");
    }
    #[test]
    fn terminal_native_key_borrow_keeps_actual_storage_after_slot_loss_and_blocks_close() {
        let (_fixture, path) = setup();
        let cell = cell(&path, Instant::now() + Duration::from_secs(5));
        let slot = Arc::new(super::super::CredentialSlot {
            source_jobs: super::super::SourceRegistry::new(cell.clone()),
            files: cell.clone(),
            version: "v1".into(),
            held: AtomicBool::new(false),
            consumer_certificate: std::sync::OnceLock::new(),
            consumer_sources: std::sync::OnceLock::new(),
            consumer_held: AtomicBool::new(false),
            consumer_clock_held: AtomicBool::new(false),
            consumer_preparation_held: AtomicBool::new(false),
        });
        let weak_slot = Arc::downgrade(&slot);
        let weak_cell = Arc::downgrade(&cell);
        std::thread::scope(|scope| {
            let (ready_tx, ready_rx) = mpsc::channel();
            let (inspect_tx, inspect_rx) = mpsc::channel();
            let (observed_tx, observed_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let (closed_tx, closed_rx) = mpsc::channel();
            let native_cell = slot.files.clone(); // Terminal cell only, no slot.
            let borrower = scope.spawn(move || {
                let borrowed = native_cell.borrow().unwrap();
                borrowed.check().unwrap();
                ready_tx.send(()).unwrap();
                if inspect_rx.recv().is_err() {
                    return;
                }
                assert!(matches!(
                    borrowed.check(),
                    Err(MailboxHostError::CredentialInputsClosed)
                ));
                // Actual File still belongs to this guard while close waits.
                borrowed.file.as_ref().unwrap().check().unwrap();
                observed_tx.send(()).unwrap();
                let _ = release_rx.recv();
                drop(borrowed);
            });
            ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            drop(slot);
            assert!(weak_slot.upgrade().is_none());
            let closing_cell = cell.clone();
            let closer = scope.spawn(move || {
                let result = closing_cell.close();
                closed_tx.send(()).unwrap();
                result
            });
            let wait_cut = Instant::now() + Duration::from_secs(2);
            while !cell.is_closing() {
                assert!(
                    Instant::now() < wait_cut,
                    "close did not enter terminal cell"
                );
                std::thread::yield_now();
            }
            assert!(!cell.is_closed());
            assert!(matches!(
                cell.borrow(),
                Err(MailboxHostError::CredentialInputsClosed)
            ));
            inspect_tx.send(()).unwrap();
            observed_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(matches!(
                closed_rx.try_recv(),
                Err(mpsc::TryRecvError::Empty)
            ));
            release_tx.send(()).unwrap();
            borrower.join().unwrap();
            closer.join().unwrap().unwrap();
            closed_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        });
        assert!(cell.is_closed());
        assert!(cell.files.lock().unwrap().is_none());
        drop(cell);
        assert!(weak_cell.upgrade().is_none());
        println!("mailbox terminal native key-borrow witness: same actual private cell/File survives original private slot loss, close stops new/current borrow admission and blocks storage retirement until actual native guard releases; both native threads joined, no retained slot/cell cycle. No original Node/Call, producer/grant/provider/paid/refund/zeroization proof");
    }
    #[test]
    fn terminal_borrow_rechecks_first_key_cut_without_renewal() {
        let (_fixture, path) = setup();
        let cut = Instant::now() + Duration::from_millis(100);
        let cell = cell(&path, cut);
        let borrowed = cell.borrow().unwrap();
        borrowed.check().unwrap();
        std::thread::sleep(
            cut.saturating_duration_since(Instant::now()) + Duration::from_millis(1),
        );
        assert!(matches!(borrowed.check(), Err(MailboxHostError::Source(_))));
        drop(borrowed);
        assert!(matches!(cell.borrow(), Err(MailboxHostError::Source(_))));
        cell.close().unwrap();
        assert!(cell.is_closed());
    }
}
