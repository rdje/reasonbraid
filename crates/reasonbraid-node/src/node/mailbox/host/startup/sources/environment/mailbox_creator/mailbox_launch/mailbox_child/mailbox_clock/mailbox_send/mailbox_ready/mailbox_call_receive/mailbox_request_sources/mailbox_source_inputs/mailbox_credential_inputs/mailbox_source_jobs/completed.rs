//! Retained terminal metadata reader; no original completion/accounting grant.
use super::*;
use crate::channel::MailboxLeasePin;
use crate::node::host_admission::MailboxSourceCompletedData;

// Only terminal guards cross the native boundary. Neither this snapshot nor
// its metadata can manufacture an original Host/Call/source completion owner.
struct CompletionGuards {
    process: Arc<MailboxSourceProcess>,
    files: Arc<WorkerSources>,
    key: Arc<CredentialCell>,
    inputs: Arc<BoundInputs>,
    call: serde_json::Value,
    pin: Arc<MailboxLeasePin>,
}
impl CompletionGuards {
    fn check(&self) -> io::Result<()> {
        self.inputs.check().map_err(io::Error::other)?;
        self.files.check()?;
        self.key.check().map_err(io::Error::other)?;
        self.pin
            .check_current()
            .map_err(|error| io::Error::new(io::ErrorKind::PermissionDenied, error))?;
        self.process.check_completion_call(&self.call)
    }
}
impl MailboxSourceJobs {
    pub(in super::super) fn check_completion_dispatch(
        &self,
        pin: &Arc<MailboxLeasePin>,
    ) -> Result<(), Arc<io::Error>> {
        if self.closing.load(Ordering::Acquire) {
            return Err(Arc::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        if !self
            .dispatch_pin
            .get()
            .is_some_and(|actual| Arc::ptr_eq(actual, pin))
        {
            return Err(Arc::new(io::Error::new(
                io::ErrorKind::InvalidData,
                "same original completion dispatch pin required",
            )));
        }
        self.completion_guards()?
            .check()
            .map_err(|error| self.process.remember(error))
    }
    /// Actual reader and original source wait, never a supplied status. The
    /// first cut bounds observation; cleanup still owns all handles on refusal.
    pub(in super::super) async fn wait_completed_source(
        &self,
    ) -> Result<&MailboxSourceCompletedData, Arc<io::Error>> {
        self.wait_completed().await?;
        let native = match self.native.get() {
            Some(Ok(job)) => job,
            Some(Err(error)) => return Err(error.clone()),
            None => {
                return Err(self
                    .process
                    .remember(io::Error::from(io::ErrorKind::WouldBlock)))
            }
        };
        match tokio::time::timeout_at(
            tokio::time::Instant::from_std(self.process.deadline()),
            native.wait(),
        )
        .await
        {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return Err(self.process.remember_shared(error)),
            Err(_) => {
                let first = self
                    .process
                    .remember(io::Error::from(io::ErrorKind::TimedOut));
                let _ = self.request_stop();
                return Err(first);
            }
        }
        self.check_completed_source()
    }
    pub(in super::super) fn check_completed_source(
        &self,
    ) -> Result<&MailboxSourceCompletedData, Arc<io::Error>> {
        self.check_completed_native()?;
        self.completion_guards()?
            .check()
            .map_err(|error| self.process.remember(error))?;
        self.completed_data()
    }
    fn check_completed_native(&self) -> Result<(), Arc<io::Error>> {
        if let Some(error) = self.process.first_error() {
            return Err(error);
        }
        if !self
            .native
            .get()
            .is_some_and(|entry| entry.as_ref().is_ok_and(NativeJob::is_joined))
            || !self
                .completed
                .get()
                .is_some_and(|entry| entry.as_ref().is_ok_and(NativeJob::is_joined))
        {
            return Err(Arc::new(io::Error::from(io::ErrorKind::WouldBlock)));
        }
        if !matches!(self.process.joined_status(), Some(Some(status)) if status.success()) {
            return Err(self.process.remember(io::Error::new(
                io::ErrorKind::InvalidData,
                "actual completed source exit0 required",
            )));
        }
        Ok(())
    }
    /// Physical joined observations only. The original consumer must separately
    /// lend its accepted completion slot; this does not grant current source use.
    pub(in super::super) fn joined_completed_source(
        &self,
    ) -> Result<&MailboxSourceCompletedData, Arc<io::Error>> {
        self.check_completed_native()?;
        let guards = self.completion_guards()?; // Actual joined Dispatch and retained bindings.
        guards.pin.check_current().map_err(|error| {
            self.process
                .remember(io::Error::new(io::ErrorKind::PermissionDenied, error))
        })?;
        self.completed_data()
    }
    fn completed_data(&self) -> Result<&MailboxSourceCompletedData, Arc<io::Error>> {
        self.process.completed_data().ok_or_else(|| {
            self.process.remember(io::Error::other(
                "actual source completion metadata missing after source join",
            ))
        })
    }
    fn completion_guards(&self) -> Result<CompletionGuards, Arc<io::Error>> {
        let missing = || {
            self.process
                .remember(io::Error::from(io::ErrorKind::WouldBlock))
        };
        match self.dispatch.get() {
            Some(Ok(job)) if job.is_joined() && self.process.dispatch_written() => {}
            Some(Err(error)) => return Err(error.clone()),
            _ => return Err(missing()),
        }
        Ok(CompletionGuards {
            process: self.process.clone(),
            files: self.files.clone(),
            key: self.key.clone(),
            inputs: self.ready_inputs.get().ok_or_else(missing)?.clone(),
            call: self.ready_call.get().ok_or_else(missing)?.clone(),
            pin: self.dispatch_pin.get().ok_or_else(missing)?.clone(),
        })
    }
    /// Private original factory only. No supplied frame, source, Call, cut or
    /// callback. The same actual registered Dispatch must already be joined.
    pub(in super::super) fn start_completed(&self) -> Result<(), Arc<io::Error>> {
        let _gate = self.gate.lock().map_err(|_| {
            self.process
                .remember(io::Error::other("source job gate poisoned"))
        })?;
        if self.closing.load(Ordering::Acquire) {
            return Err(Arc::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        if self.completed_attempted.swap(true, Ordering::AcqRel) {
            return Err(Arc::new(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "source completion job already attempted",
            )));
        }
        if let Some(error) = self.process.first_error() {
            return Err(error);
        }
        let guards = self.completion_guards()?;
        // Deliberately no check_started/check_ready here: terminal EOF may be
        // available after a natural Child exit. Current terminal guards remain.
        guards
            .check()
            .map_err(|error| self.process.remember(error))?;
        #[cfg(test)]
        let mut pause = self.completed_pause.lock().unwrap().take();
        let process = self.process.clone();
        let (registered, signal) = std::sync::mpsc::channel();
        let made = NativeJob::spawn("rb-mailbox-source-completed", move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                signal.recv().map_err(io::Error::other)?;
                let read = (|| {
                    guards.check()?;
                    process.receive_completed(&guards.call)?;
                    guards.check()
                })()
                .map_err(|error| process.remember(error));
                // Preserve actual result/first cause before a canceled wait or
                // a later root cleanup can lose its observer.
                #[cfg(test)]
                NativePause::at(&mut pause, false)?;
                read.map_err(|error| io::Error::new(error.kind(), error))?;
                process.failure_result()
            }));
            match outcome {
                Ok(Ok(())) => process.failure_result(),
                Ok(Err(error)) => {
                    process.remember(error);
                    let _ = process.stop();
                    process.failure_result()
                }
                Err(payload) => {
                    process.remember(io::Error::other(
                        "original source completion operation panicked",
                    ));
                    let _ = process.stop();
                    std::panic::resume_unwind(payload);
                }
            }
        })
        .map_err(|error| self.process.remember(error));
        if let Err(unretained) = self.completed.set(made) {
            drop(registered);
            drop(unretained);
            return Err(self
                .process
                .remember(io::Error::other("source completion job already retained")));
        }
        match self
            .completed
            .get()
            .expect("actual completion handle retained")
        {
            Ok(_) => registered.send(()).map_err(|error| {
                let first = self.process.remember(io::Error::other(error));
                let _ = self.process.stop();
                first
            }),
            Err(error) => {
                self.key.stop();
                let _ = self.process.stop();
                Err(error.clone())
            }
        }
    }
    /// Join the same retained native reader. Its physical metadata remains on
    /// the actual process; caller cancellation neither takes it nor retries IO.
    pub(in super::super) async fn wait_completed(
        &self,
    ) -> Result<&MailboxSourceCompletedData, Arc<io::Error>> {
        let outcome = match self.completed.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => {
                return Err(self
                    .process
                    .first_error()
                    .unwrap_or_else(|| Arc::new(io::Error::from(io::ErrorKind::WouldBlock))))
            }
        };
        if let Err(error) = outcome {
            return Err(self.process.remember_shared(error));
        }
        if let Some(error) = self.process.first_error() {
            return Err(error);
        }
        if self.closing.load(Ordering::Acquire) {
            return Err(Arc::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        self.completion_guards()?
            .check()
            .map_err(|error| self.process.remember(error))?;
        self.process.completed_data().ok_or_else(|| {
            self.process.remember(io::Error::other(
                "actual source completion metadata missing after join",
            ))
        })
    }
    #[cfg(test)]
    pub(in super::super) fn pause_completed_for_control(
        &self,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        *self.completed_pause.lock().unwrap() = Some(NativePause {
            before_start: false,
            entered,
            release,
        });
    }
    #[cfg(test)]
    pub(in super::super) fn completed_joined_for_control(&self) -> bool {
        self.completed
            .get()
            .is_some_and(|entry| entry.as_ref().is_ok_and(NativeJob::is_joined))
    }
}
