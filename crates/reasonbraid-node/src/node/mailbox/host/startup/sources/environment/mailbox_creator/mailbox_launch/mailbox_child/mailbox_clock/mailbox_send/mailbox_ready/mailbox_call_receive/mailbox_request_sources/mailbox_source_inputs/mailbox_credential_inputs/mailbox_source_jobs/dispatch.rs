//! Retained current dispatch writer; original fresh admission is a separate owner.
use super::*;
use crate::channel::MailboxLeasePin;

// Only terminal resources enter the native closure, never a Host/slot/registry.
struct DispatchGuards {
    process: Arc<MailboxSourceProcess>,
    files: Arc<WorkerSources>,
    key: Arc<CredentialCell>,
    inputs: Arc<BoundInputs>,
    call: serde_json::Value,
    pin: Arc<MailboxLeasePin>,
}
impl DispatchGuards {
    fn check(&self) -> io::Result<()> {
        self.inputs.check().map_err(io::Error::other)?;
        self.files.check()?;
        self.key.check().map_err(io::Error::other)?;
        self.process.check_ready(&self.call)?;
        self.pin
            .check_current()
            .map_err(|error| io::Error::new(io::ErrorKind::PermissionDenied, error))
    }
}
impl MailboxSourceJobs {
    /// Internal original-grant caller only. Derive inputs/Call/Ready from this
    /// same retained source job, accept no supplied frame/source or new cut.
    /// The actual original factory must capture the fresh pin before calling.
    pub(in super::super) fn start_dispatch(
        &self,
        pin: Arc<MailboxLeasePin>,
    ) -> Result<(), Arc<io::Error>> {
        let _gate = self.gate.lock().map_err(|_| {
            self.process
                .remember(io::Error::other("source job gate poisoned"))
        })?;
        if self.closing.load(Ordering::Acquire) {
            return Err(Arc::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        if self.dispatch_attempted.swap(true, Ordering::AcqRel) {
            return Err(Arc::new(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "source dispatch job already attempted",
            )));
        }
        let inputs = self
            .ready_inputs
            .get()
            .ok_or_else(|| {
                self.process
                    .remember(io::Error::from(io::ErrorKind::WouldBlock))
            })?
            .clone();
        let call = self
            .ready_call
            .get()
            .ok_or_else(|| {
                self.process
                    .remember(io::Error::from(io::ErrorKind::WouldBlock))
            })?
            .clone();
        self.check_ready(&inputs, &call)
            .map_err(|error| self.process.remember_shared(error))?;
        self.dispatch_pin.set(pin.clone()).map_err(|_| {
            self.process
                .remember(io::Error::other("source dispatch pin already retained"))
        })?;
        let guards = DispatchGuards {
            process: self.process.clone(),
            files: self.files.clone(),
            key: self.key.clone(),
            inputs,
            call,
            pin,
        };
        #[cfg(test)]
        let [mut before, mut after] = std::mem::take(&mut *self.dispatch_pause.lock().unwrap());
        let process = self.process.clone();
        let (registered, signal) = std::sync::mpsc::channel();
        let made = NativeJob::spawn("rb-mailbox-source-dispatch", move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                signal.recv().map_err(io::Error::other)?;
                #[cfg(test)]
                NativePause::at(&mut before, true)?;
                let written = (|| {
                    guards.check()?;
                    process.send_dispatch(&guards.call, || guards.check())?;
                    guards.check()
                })()
                .map_err(|error| process.remember(error));
                // Retain the original cause before any later cleanup/wait can
                // be canceled. The actual guards survive this pause and join.
                #[cfg(test)]
                NativePause::at(&mut after, false)?;
                written.map_err(|error| io::Error::new(error.kind(), error))?;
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
                    process.remember(io::Error::other(
                        "original source dispatch operation panicked",
                    ));
                    let _ = process.stop();
                    std::panic::resume_unwind(payload);
                }
            }
        })
        .map_err(|error| self.process.remember(error));
        if let Err(unretained) = self.dispatch.set(made) {
            drop(registered);
            drop(unretained);
            return Err(self
                .process
                .remember(io::Error::other("source dispatch job already retained")));
        }
        match self
            .dispatch
            .get()
            .expect("actual dispatch handle retained")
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
    pub(in super::super) async fn wait_dispatch(&self) -> Result<(), Arc<io::Error>> {
        let result = match self.dispatch.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => {
                return Err(self
                    .process
                    .first_error()
                    .unwrap_or_else(|| Arc::new(io::Error::from(io::ErrorKind::WouldBlock))))
            }
        };
        if let Err(error) = result {
            return Err(self.process.remember_shared(error));
        }
        self.process.first_error().map_or(Ok(()), Err)
    }
    pub(in super::super) fn check_dispatch(
        &self,
        pin: &Arc<MailboxLeasePin>,
    ) -> Result<(), Arc<io::Error>> {
        if let Some(error) = self.process.first_error() {
            return Err(error);
        }
        if self.closing.load(Ordering::Acquire)
            || !self
                .dispatch_pin
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, pin))
        {
            return Err(Arc::new(io::Error::new(
                io::ErrorKind::InvalidData,
                "same current dispatch pin required",
            )));
        }
        match self.dispatch.get() {
            Some(Ok(job)) if job.is_joined() && self.process.dispatch_written() => {}
            Some(Err(error)) => return Err(error.clone()),
            _ => return Err(Arc::new(io::Error::from(io::ErrorKind::WouldBlock))),
        }
        let inputs = self
            .ready_inputs
            .get()
            .expect("dispatch retained Ready inputs");
        let call = self.ready_call.get().expect("dispatch retained Ready Call");
        self.check_ready(inputs, call)?;
        self.key
            .check()
            .map_err(|error| Arc::new(io::Error::other(error)))?;
        self.files.check().map_err(Arc::new)?;
        pin.check_current()
            .map_err(|error| Arc::new(io::Error::new(io::ErrorKind::PermissionDenied, error)))
    }
    #[cfg(test)]
    pub(in super::super) fn pause_dispatch_for_control(
        &self,
        before_write: bool,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        self.dispatch_pause.lock().unwrap()[usize::from(!before_write)] = Some(NativePause {
            before_start: before_write,
            entered,
            release,
        });
    }
    #[cfg(test)]
    pub(in super::super) fn dispatch_joined_for_control(&self) -> bool {
        self.dispatch
            .get()
            .is_some_and(|entry| entry.as_ref().is_ok_and(NativeJob::is_joined))
    }
}
