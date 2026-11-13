//! Fixed native source job; captures terminal guards, never original owner slots.
use super::{CredentialCell, WorkerSources};
use crate::node::host_admission::{MailboxSourceBuilder, MailboxSourceEndpoint, MailboxSourceEnvironment, MailboxSourceProcess};
use crate::node::mailbox::host::startup::sources::environment::mailbox_creator::mailbox_launch::mailbox_child::mailbox_job::NativeJob;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

mod completed;
mod dispatch;
mod preparation;
mod ready;
use super::mailbox_consumer::BoundInputs;

pub(super) struct MailboxSourceJobs {
    // Actual thread handle drops/joins before terminal guards and key storage.
    completed: OnceLock<Result<NativeJob, Arc<io::Error>>>,
    completed_attempted: AtomicBool,
    #[cfg(test)]
    completed_pause: Mutex<Option<NativePause>>,
    dispatch: OnceLock<Result<NativeJob, Arc<io::Error>>>,
    ready: OnceLock<Result<NativeJob, Arc<io::Error>>>,
    preparation: OnceLock<Result<NativeJob, Arc<io::Error>>>,
    clock: OnceLock<Result<NativeJob, Arc<io::Error>>>,
    cleanup: OnceLock<Result<NativeJob, Arc<io::Error>>>,
    native: OnceLock<Result<NativeJob, Arc<io::Error>>>,
    ready_inputs: OnceLock<Arc<BoundInputs>>,
    ready_call: OnceLock<serde_json::Value>,
    ready_attempted: AtomicBool,
    dispatch_attempted: AtomicBool,
    dispatch_pin: OnceLock<Arc<crate::channel::MailboxLeasePin>>,
    #[cfg(test)]
    dispatch_pause: Mutex<[Option<NativePause>; 2]>,
    #[cfg(test)]
    ready_pause: Mutex<Option<NativePause>>,
    gate: Mutex<()>,
    closing: AtomicBool,
    process: Arc<MailboxSourceProcess>,
    files: Arc<WorkerSources>,
    key: Arc<CredentialCell>,
    attempted: AtomicBool,
    clock_attempted: AtomicBool,
    preparation_attempted: AtomicBool,
    #[cfg(test)]
    pause: Mutex<Option<NativePause>>,
    #[cfg(test)]
    clock_pause: Mutex<Option<NativePause>>,
    #[cfg(test)]
    clock_panic: AtomicBool,
    #[cfg(test)]
    preparation_pause: Mutex<Option<NativePause>>,
    #[cfg(test)]
    preparation_panic: AtomicBool,
}
#[cfg(test)]
struct NativePause {
    before_start: bool,
    entered: std::sync::mpsc::SyncSender<()>,
    release: std::sync::mpsc::Receiver<()>,
}
#[cfg(test)]
impl NativePause {
    fn at(pause: &mut Option<Self>, before_start: bool) -> io::Result<()> {
        if pause
            .as_ref()
            .is_some_and(|pause| pause.before_start == before_start)
        {
            let pause = pause.take().expect("fixed test pause");
            pause.entered.send(()).map_err(io::Error::other)?;
            pause
                .release
                .recv_timeout(std::time::Duration::from_secs(5))
                .map_err(io::Error::other)?;
        }
        Ok(())
    }
}
impl MailboxSourceJobs {
    pub(super) fn prepare(
        builder: MailboxSourceBuilder,
        endpoint: Arc<MailboxSourceEndpoint>,
        files: Arc<WorkerSources>,
        key: Arc<CredentialCell>,
    ) -> io::Result<Arc<Self>> {
        files.check()?;
        let process = MailboxSourceProcess::prepare(builder, endpoint)?;
        Ok(Arc::new(Self {
            completed: OnceLock::new(),
            completed_attempted: AtomicBool::new(false),
            #[cfg(test)]
            completed_pause: Mutex::new(None),
            dispatch: OnceLock::new(),
            dispatch_attempted: AtomicBool::new(false),
            dispatch_pin: OnceLock::new(),
            #[cfg(test)]
            dispatch_pause: Mutex::new([None, None]),
            ready: OnceLock::new(),
            ready_inputs: OnceLock::new(),
            ready_call: OnceLock::new(),
            ready_attempted: AtomicBool::new(false),
            #[cfg(test)]
            ready_pause: Mutex::new(None),
            preparation: OnceLock::new(),
            clock: OnceLock::new(),
            cleanup: OnceLock::new(),
            native: OnceLock::new(),
            gate: Mutex::new(()),
            closing: AtomicBool::new(false),
            process,
            files,
            key,
            attempted: AtomicBool::new(false),
            clock_attempted: AtomicBool::new(false),
            preparation_attempted: AtomicBool::new(false),
            #[cfg(test)]
            pause: Mutex::new(None),
            #[cfg(test)]
            clock_pause: Mutex::new(None),
            #[cfg(test)]
            clock_panic: AtomicBool::new(false),
            #[cfg(test)]
            preparation_pause: Mutex::new(None),
            #[cfg(test)]
            preparation_panic: AtomicBool::new(false),
        }))
    }
    pub(super) fn process(&self) -> &Arc<MailboxSourceProcess> {
        &self.process
    }
    pub(super) fn check_bindings(
        &self,
        environment: &Arc<MailboxSourceEnvironment>,
        endpoint: &Arc<MailboxSourceEndpoint>,
        files: &Arc<WorkerSources>,
        key: &Arc<CredentialCell>,
    ) -> io::Result<()> {
        if !Arc::ptr_eq(&self.files, files) || !Arc::ptr_eq(&self.key, key) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "original source files and key cell required",
            ));
        }
        self.process.check_bindings(environment, endpoint)?;
        self.files.check()?;
        self.key.check().map_err(io::Error::other)
    }
    #[cfg(test)]
    pub(super) async fn wait_native_for_control(&self) -> Result<(), Arc<io::Error>> {
        self.native
            .get()
            .expect("actual native claim")
            .as_ref()
            .unwrap()
            .wait()
            .await
    }
    #[cfg(test)]
    pub(super) fn pause_for_control(
        &self,
        before_start: bool,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        *self.pause.lock().unwrap() = Some(NativePause {
            before_start,
            entered,
            release,
        });
    }
    #[cfg(test)]
    pub(super) fn cleanup_registered_for_control(&self) -> bool {
        self.cleanup.get().is_some()
    }
    #[cfg(test)]
    pub(super) fn pause_clock_for_control(
        &self,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        *self.clock_pause.lock().unwrap() = Some(NativePause {
            before_start: false,
            entered,
            release,
        });
    }
    #[cfg(test)]
    pub(super) fn panic_clock_for_control(&self) {
        self.clock_panic.store(true, Ordering::Release);
    }
    #[cfg(test)]
    pub(super) fn assert_no_dispatch_for_control(&self) {
        assert!(self.dispatch.get().is_none());
        assert!(!self.process.dispatch_written());
    }
    #[cfg(test)]
    pub(super) fn assert_dispatch_published_for_control(&self) {
        assert!(self.dispatch_joined_for_control());
        assert!(self.process.dispatch_written());
    }
    #[cfg(test)]
    pub(super) fn source_and_drain_joined_for_control(&self) -> bool {
        self.native
            .get()
            .is_some_and(|entry| entry.as_ref().is_ok_and(NativeJob::is_joined))
            && self
                .cleanup
                .get()
                .is_some_and(|entry| entry.as_ref().is_ok_and(NativeJob::is_joined))
            && self.process.joined_status().is_some()
    }
    pub(super) fn start(&self) -> Result<(), Arc<io::Error>> {
        let _gate = self.gate.lock().map_err(|_| {
            self.process
                .remember(io::Error::other("source job gate poisoned"))
        })?;
        if self.closing.load(Ordering::Acquire) {
            return Err(Arc::new(io::Error::other("source jobs closed")));
        }
        if self.attempted.swap(true, Ordering::AcqRel) {
            return Err(Arc::new(io::Error::other(
                "source native job already attempted",
            )));
        }
        let (process, files, key) = (self.process.clone(), self.files.clone(), self.key.clone());
        #[cfg(test)]
        let mut pause = self.pause.lock().unwrap().take();
        let made = NativeJob::spawn("rb-mailbox-source", move || {
            let loan = match key.prepare_stdin() {
                Ok(loan) => loan,
                Err(error) => {
                    process.remember(io::Error::other(error));
                    return process.failure_result();
                }
            };
            if let Err(error) = files.check() {
                process.remember(error);
                return process.failure_result();
            }
            #[cfg(test)]
            if let Err(error) = NativePause::at(&mut pause, true) {
                process.remember(error);
                return process.failure_result();
            }
            // An unexpected unwind must not release this actual key/header
            // loan before consuming the actual Child. Keep the original panic
            // payload for NativeJob after direct drain inside the loan scope.
            let result =
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| process.run(&loan)))
                {
                    Ok(result) => result,
                    Err(payload) => {
                        process.remember(io::Error::other("original source operation panicked"));
                        if let Err(error) = process.finish() {
                            process.remember(error);
                        }
                        std::panic::resume_unwind(payload);
                    }
                };
            #[cfg(test)]
            if let Err(error) = NativePause::at(&mut pause, false) {
                process.remember(error);
            }
            let files = files.check();
            if let Err(error) = files {
                process.remember(error);
            }
            result.and(process.failure_result())
        })
        .map_err(|error| self.process.remember(error));
        self.native
            .set(made)
            .map_err(|_| Arc::new(io::Error::other("source native job already retained")))?;
        match self.native.get().expect("native source claim retained") {
            Ok(_) => Ok(()),
            Err(error) => Err(error.clone()),
        }
    }
    /// Await actual fixed publication while the native job keeps its Child/key
    /// loan through direct wait. Dropping this observer loses no handle/result.
    /// This physical event grants no clock/Call/provider/source-use permission.
    pub(super) async fn wait_start(&self) -> Result<(), Arc<io::Error>> {
        let job = match self.native.get() {
            Some(Ok(job)) => job,
            Some(Err(error)) => return Err(error.clone()),
            None => {
                return Err(Arc::new(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "original source native job not registered",
                )))
            }
        };
        loop {
            if let Some(error) = self.process.first_error() {
                return Err(error);
            }
            if std::time::Instant::now() >= self.process.deadline() {
                let first = self
                    .process
                    .remember(io::Error::from(io::ErrorKind::TimedOut));
                let _ = self.request_stop();
                return Err(first);
            }
            if let Some(result) = self.process.startup_outcome() {
                return result;
            }
            tokio::select! {
                outcome = job.wait() => {
                    // The original NativeJob retains its actual panic payload
                    // even when failure happened before process.run could start.
                    match outcome {
                        Err(error) => return Err(self.process.remember_shared(error)),
                        Ok(()) if self.process.startup_outcome().is_some() => continue,
                        Ok(()) => return Err(self.process.remember(io::Error::other(
                            "source job ended without original startup outcome"))),
                    }
                }
                _ = tokio::time::sleep(std::time::Duration::from_millis(2)) => {}
            }
        }
    }
    fn close_registration(&self) -> std::sync::MutexGuard<'_, ()> {
        let gate = match self.gate.lock() {
            Ok(gate) => gate,
            Err(error) => {
                self.process
                    .remember(io::Error::other("source job gate poisoned"));
                error.into_inner()
            }
        };
        self.closing.store(true, Ordering::Release);
        self.key.stop();
        let _ = self.process.stop(); // First error retained before any await.
        gate
    }
    pub(super) fn start_clock(&self) -> Result<(), Arc<io::Error>> {
        let _gate = self.gate.lock().map_err(|_| {
            self.process
                .remember(io::Error::other("source job gate poisoned"))
        })?;
        if self.closing.load(Ordering::Acquire) {
            return Err(Arc::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        if self.clock_attempted.swap(true, Ordering::AcqRel) {
            return Err(Arc::new(io::Error::other(
                "source clock job already attempted",
            )));
        }
        #[cfg(test)]
        let mut pause = self.clock_pause.lock().unwrap().take();
        #[cfg(test)]
        let panic_clock = self.clock_panic.load(Ordering::Acquire);
        let made = match self.process.check_started() {
            Err(error) => Err(self.process.remember(error)),
            Ok(()) => {
                let process = self.process.clone();
                NativeJob::spawn("rb-mailbox-source-clock", move || {
                    let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        process.receive_clock()?;
                        #[cfg(test)]
                        {
                            if panic_clock {
                                panic!("controlled source clock panic after actual read");
                            }
                            NativePause::at(&mut pause, false)?;
                        }
                        Ok::<(), io::Error>(())
                    }));
                    match read {
                        Ok(Ok(())) => process.failure_result(),
                        Ok(Err(error)) => {
                            process.remember(error);
                            let _ = process.stop();
                            process.failure_result()
                        }
                        Err(payload) => {
                            process.remember(io::Error::other(
                                "original source clock operation panicked",
                            ));
                            let _ = process.stop();
                            std::panic::resume_unwind(payload);
                        }
                    }
                })
                .map_err(|error| self.process.remember(error))
            }
        };
        self.clock.set(made).map_err(|_| {
            self.process
                .remember(io::Error::other("source clock already retained"))
        })?;
        match self.clock.get().expect("clock claim retained") {
            Ok(_) => Ok(()),
            Err(error) => {
                self.closing.store(true, Ordering::Release);
                self.key.stop();
                let _ = self.process.stop();
                Err(error.clone())
            }
        }
    }
    pub(super) async fn wait_clock(&self) -> Result<(), Arc<io::Error>> {
        let result = match self.clock.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => return Err(Arc::new(io::Error::from(io::ErrorKind::WouldBlock))),
        };
        if let Err(error) = result {
            return Err(self.process.remember_shared(error));
        }
        self.check_clock()
    }
    pub(super) fn check_clock(&self) -> Result<(), Arc<io::Error>> {
        if let Some(error) = self.process.first_error() {
            return Err(error);
        }
        match self.clock.get() {
            Some(Ok(job)) if job.is_joined() && self.process.clock_received().is_some() => Ok(()),
            Some(Err(error)) => Err(error.clone()),
            _ => Err(Arc::new(io::Error::from(io::ErrorKind::WouldBlock))),
        }
    }
    /// DATA upper bound from the same actual clock and immutable original cut.
    /// Flooring cannot extend the source clock captured before bootstrap.
    pub(super) fn remaining_lifetime_ms(&self) -> Result<u64, Arc<io::Error>> {
        self.check_clock()?;
        self.process.remaining_lifetime_ms().map_err(Arc::new)
    }
    /// Close registration/key admission and request original EOF without a
    /// native wait. The original root can stop all producers before joining.
    pub(super) fn request_stop(&self) -> Result<(), Arc<io::Error>> {
        let _gate = self.close_registration();
        self.process.first_error().map_or(Ok(()), Err)
    }
    pub(super) fn cleanup_joined(&self) -> bool {
        self.closing.load(Ordering::Acquire)
            && self.native.get().is_none_or(|entry| match entry {
                Ok(job) => job.is_joined(),
                Err(_) => true,
            })
            && self.cleanup.get().is_some_and(|entry| match entry {
                Ok(job) => job.is_joined(),
                Err(_) => true,
            })
            && self.clock.get().is_none_or(|entry| match entry {
                Ok(job) => job.is_joined(),
                Err(_) => true,
            })
            && self.preparation.get().is_none_or(|entry| match entry {
                Ok(job) => job.is_joined(),
                Err(_) => true,
            })
            && self.ready.get().is_none_or(|entry| match entry {
                Ok(job) => job.is_joined(),
                Err(_) => true,
            })
            && self.dispatch.get().is_none_or(|entry| match entry {
                Ok(job) => job.is_joined(),
                Err(_) => true,
            })
            && self.completed.get().is_none_or(|entry| match entry {
                Ok(job) => job.is_joined(),
                Err(_) => true,
            })
            && self.process.joined_status().is_some()
    }
    /// Retain the native drain before awaiting all actual handles. Cleanup
    /// needs no live cut; original errors are never upgraded to success.
    pub(super) async fn cleanup(&self) -> Result<(), Arc<io::Error>> {
        {
            let _gate = self.close_registration();
            if self.cleanup.get().is_none() {
                let (process, files, key) =
                    (self.process.clone(), self.files.clone(), self.key.clone());
                let made = NativeJob::spawn("rb-mailbox-source-cleanup", move || {
                    let _guards = (files, key);
                    if let Err(error) = process.finish() {
                        process.remember(error);
                    }
                    process.failure_result()
                })
                .map_err(|error| self.process.remember(error));
                // The registration gate makes this the only writer. Retain the
                // actual cleanup handle/result before this future can suspend.
                if self.cleanup.set(made).is_err() {
                    self.process
                        .remember(io::Error::other("source cleanup already retained"));
                }
            }
        }; // Registration closes before inspecting native handle; no lock across await.
        let native = match self.native.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => Ok(()),
        };
        let joined = match self.cleanup.get().expect("original cleanup retained") {
            Ok(job) => job.wait().await,
            Err(error) => {
                // Thread creation failed: the source job has been consumed
                // above; final drain is still mandatory, never a success claim.
                if let Err(error) = self.process.finish() {
                    self.process.remember(error);
                }
                Err(error.clone())
            }
        };
        let clock = match self.clock.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => Ok(()),
        };
        if let Err(error) = &clock {
            self.process.remember_shared(error.clone());
        }
        let preparation = match self.preparation.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => Ok(()),
        };
        if let Err(error) = &preparation {
            self.process.remember_shared(error.clone());
        }
        let ready = match self.ready.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => Ok(()),
        };
        if let Err(error) = &ready {
            self.process.remember_shared(error.clone());
        }
        let dispatch = match self.dispatch.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => Ok(()),
        };
        if let Err(error) = &dispatch {
            self.process.remember_shared(error.clone());
        }
        let completed = match self.completed.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => Ok(()),
        };
        if let Err(error) = &completed {
            self.process.remember_shared(error.clone());
        }
        let result = native
            .and(clock)
            .and(preparation)
            .and(ready)
            .and(dispatch)
            .and(completed)
            .and(joined);
        match self.process.first_error() {
            Some(error) => Err(error),
            None => result,
        }
    }
}
impl Drop for MailboxSourceJobs {
    fn drop(&mut self) {
        self.key.stop();
        let _ = self.process.stop();
        // NativeJob's exclusive Drop joins before process/files/key fields drop.
    }
}
