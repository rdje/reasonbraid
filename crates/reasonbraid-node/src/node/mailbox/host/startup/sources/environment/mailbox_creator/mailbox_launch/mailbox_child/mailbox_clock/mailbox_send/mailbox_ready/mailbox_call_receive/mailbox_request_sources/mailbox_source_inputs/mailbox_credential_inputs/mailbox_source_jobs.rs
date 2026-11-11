//! Fixed native source job; captures terminal guards, never original owner slots.
use super::{CredentialCell, WorkerSources};
use crate::node::host_admission::{MailboxSourceBuilder, MailboxSourceEndpoint, MailboxSourceProcess};
use crate::node::mailbox::host::startup::sources::environment::mailbox_creator::mailbox_launch::mailbox_child::mailbox_job::NativeJob;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub(super) struct MailboxSourceJobs {
    // Actual thread handle drops/joins before terminal guards and key storage.
    native: OnceLock<Result<NativeJob, Arc<io::Error>>>,
    gate: Mutex<()>,
    closing: AtomicBool,
    process: Arc<MailboxSourceProcess>,
    files: Arc<WorkerSources>,
    key: Arc<CredentialCell>,
    attempted: AtomicBool,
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
            native: OnceLock::new(),
            gate: Mutex::new(()),
            closing: AtomicBool::new(false),
            process,
            files,
            key,
            attempted: AtomicBool::new(false),
        }))
    }
    pub(super) fn process(&self) -> &Arc<MailboxSourceProcess> {
        &self.process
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
            let result = process.run(&loan); // Direct source wait stays inside loan scope.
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
    /// Consume actual thread before final process drain. No admission/live cut
    /// check is needed for cleanup; original errors are never upgraded to success.
    pub(super) async fn cleanup(&self) -> Result<(), Arc<io::Error>> {
        let poison = {
            let (_gate, poison) = match self.gate.lock() {
                Ok(gate) => (gate, None),
                Err(error) => (
                    error.into_inner(),
                    Some(
                        self.process
                            .remember(io::Error::other("source job gate poisoned")),
                    ),
                ),
            };
            self.closing.store(true, Ordering::Release);
            poison
        }; // Registration closes before inspecting native handle; no lock across await.
        let stop = self.process.stop().map_err(Arc::new);
        let native = match self.native.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => Ok(()),
        };
        let joined = self.process.finish().map_err(Arc::new);
        let result = native.and(stop).and(joined).and(poison.map_or(Ok(()), Err));
        match self.process.first_error() {
            Some(error) => Err(error),
            None => result,
        }
    }
}
impl Drop for MailboxSourceJobs {
    fn drop(&mut self) {
        let _ = self.process.stop();
        // NativeJob's exclusive Drop joins before process/files/key fields drop.
    }
}
