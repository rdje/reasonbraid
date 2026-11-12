//! Retained actual Ready reader and terminal files, no original owner cycle.
use super::*;
impl MailboxSourceJobs {
    pub(in super::super) fn start_ready(
        &self,
        inputs: Arc<BoundInputs>,
        call: serde_json::Value,
    ) -> Result<(), Arc<io::Error>> {
        let _gate = self.gate.lock().map_err(|_| {
            self.process
                .remember(io::Error::other("source job gate poisoned"))
        })?;
        if self.closing.load(Ordering::Acquire) {
            return Err(Arc::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        if self.ready_attempted.swap(true, Ordering::AcqRel) {
            return Err(Arc::new(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "source Ready job already attempted",
            )));
        }
        self.ready_inputs.set(inputs.clone()).map_err(|_| {
            self.process
                .remember(io::Error::other("source Ready files already retained"))
        })?;
        self.ready_call.set(call.clone()).map_err(|_| {
            self.process
                .remember(io::Error::other("source Ready labels already retained"))
        })?;
        #[cfg(test)]
        let mut pause = self.ready_pause.lock().unwrap().take();
        let (process, files, key) = (self.process.clone(), self.files.clone(), self.key.clone());
        let (registered, signal) = std::sync::mpsc::channel();
        let made = NativeJob::spawn("rb-mailbox-source-ready", move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                signal.recv().map_err(io::Error::other)?;
                #[cfg(test)]
                NativePause::at(&mut pause, true)?;
                let read = (|| {
                    inputs.check().map_err(io::Error::other)?;
                    files.check()?;
                    key.check().map_err(io::Error::other)?;
                    process.receive_ready(&call)?;
                    inputs.check().map_err(io::Error::other)?;
                    files.check()?;
                    key.check().map_err(io::Error::other)?;
                    process.check_started()
                })()
                .map_err(|error| process.remember(error));
                // Preserve actual first cause before any controlled pause or
                // later cleanup observer can return/drop its future.
                #[cfg(test)]
                NativePause::at(&mut pause, false)?;
                read.map_err(|error| io::Error::new(error.kind(), error))?;
                process.failure_result()
            }));
            match result {
                Ok(Ok(())) => process.failure_result(),
                Ok(Err(error)) => {
                    process.remember(error);
                    let _ = process.stop();
                    process.failure_result()
                }
                Err(payload) => {
                    process.remember(io::Error::other("original source Ready operation panicked"));
                    let _ = process.stop();
                    std::panic::resume_unwind(payload);
                }
            }
        })
        .map_err(|error| self.process.remember(error));
        if let Err(unretained) = self.ready.set(made) {
            drop(registered);
            drop(unretained);
            return Err(self
                .process
                .remember(io::Error::other("source Ready job already retained")));
        }
        match self.ready.get().expect("actual Ready handle retained") {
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
    pub(in super::super) async fn wait_ready(&self) -> Result<(), Arc<io::Error>> {
        let outcome = match self.ready.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => return Err(Arc::new(io::Error::from(io::ErrorKind::WouldBlock))),
        };
        if let Err(error) = outcome {
            return Err(self.process.remember_shared(error));
        }
        self.check_ready(
            self.ready_inputs
                .get()
                .expect("Ready files retained before job"),
            self.ready_call
                .get()
                .expect("Ready labels retained before job"),
        )
    }
    pub(in super::super) fn check_ready(
        &self,
        inputs: &Arc<BoundInputs>,
        expected: &serde_json::Value,
    ) -> Result<(), Arc<io::Error>> {
        if let Some(error) = self.process.first_error() {
            return Err(error);
        }
        if self.closing.load(Ordering::Acquire)
            || !self
                .ready_inputs
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, inputs))
            || self.ready_call.get() != Some(expected)
        {
            return Err(Arc::new(io::Error::new(
                io::ErrorKind::InvalidData,
                "same current source Ready files/Call required",
            )));
        }
        match self.ready.get() {
            Some(Ok(job)) if job.is_joined() => {}
            Some(Err(error)) => return Err(error.clone()),
            _ => return Err(Arc::new(io::Error::from(io::ErrorKind::WouldBlock))),
        }
        inputs
            .check()
            .map_err(|error| Arc::new(io::Error::other(error)))?;
        self.process.check_ready(expected).map_err(Arc::new)
    }
    #[cfg(test)]
    pub(in super::super) fn pause_ready_for_control(
        &self,
        before_read: bool,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        *self.ready_pause.lock().unwrap() = Some(NativePause {
            before_start: before_read,
            entered,
            release,
        });
    }
    #[cfg(test)]
    pub(in super::super) fn ready_joined_for_control(&self) -> bool {
        self.ready
            .get()
            .is_some_and(|entry| entry.as_ref().is_ok_and(NativeJob::is_joined))
    }
}
