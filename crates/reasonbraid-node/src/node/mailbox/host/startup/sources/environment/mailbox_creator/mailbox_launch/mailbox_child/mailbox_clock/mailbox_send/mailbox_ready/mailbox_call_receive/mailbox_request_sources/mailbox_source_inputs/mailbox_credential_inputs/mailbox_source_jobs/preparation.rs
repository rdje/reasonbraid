//! Fixed once preparation writer; only terminal guards and original labels.
use super::super::mailbox_consumer::preparation::PreparationData;
use super::*;

/// Original unreissuable stage claim across SQL waits. Never captured by a job.
pub(in super::super) struct PreparationClaim {
    jobs: Arc<MailboxSourceJobs>,
}
impl MailboxSourceJobs {
    pub(in super::super) fn claim_preparation(
        self: &Arc<Self>,
    ) -> Result<PreparationClaim, Arc<io::Error>> {
        let _gate = self.gate.lock().map_err(|_| {
            self.process
                .remember(io::Error::other("source job gate poisoned"))
        })?;
        if self.closing.load(Ordering::Acquire) {
            return Err(Arc::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        self.check_clock()?;
        self.process
            .check_started()
            .map_err(|error| self.process.remember(error))?;
        if self.preparation_attempted.swap(true, Ordering::AcqRel) {
            return Err(Arc::new(io::Error::other(
                "source preparation already claimed",
            )));
        }
        Ok(PreparationClaim { jobs: self.clone() })
    }
    pub(in super::super) async fn wait_preparation(&self) -> Result<(), Arc<io::Error>> {
        let result = match self.preparation.get() {
            Some(Ok(job)) => job.wait().await,
            Some(Err(error)) => Err(error.clone()),
            None => return Err(Arc::new(io::Error::from(io::ErrorKind::WouldBlock))),
        };
        if let Err(error) = result {
            return Err(self.process.remember_shared(error));
        }
        self.check_preparation()
    }
    pub(in super::super) fn check_preparation(&self) -> Result<(), Arc<io::Error>> {
        if let Some(error) = self.process.first_error() {
            return Err(error);
        }
        match self.preparation.get() {
            Some(Ok(job)) if job.is_joined() && self.process.preparation_written() => Ok(()),
            Some(Err(error)) => Err(error.clone()),
            _ => Err(Arc::new(io::Error::from(io::ErrorKind::WouldBlock))),
        }
    }
    #[cfg(test)]
    pub(in super::super) fn pause_preparation_for_control(
        &self,
        before_write: bool,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        *self.preparation_pause.lock().unwrap() = Some(NativePause {
            before_start: before_write,
            entered,
            release,
        });
    }
    #[cfg(test)]
    pub(in super::super) fn panic_preparation_for_control(&self) {
        self.preparation_panic.store(true, Ordering::Release);
    }
}
impl PreparationClaim {
    pub(in super::super) fn start(self, data: PreparationData) -> Result<(), Arc<io::Error>> {
        let jobs = &self.jobs;
        let _gate = jobs.gate.lock().map_err(|_| {
            jobs.process
                .remember(io::Error::other("source job gate poisoned"))
        })?;
        if jobs.closing.load(Ordering::Acquire) {
            return Err(Arc::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        jobs.check_clock()?;
        #[cfg(test)]
        let mut pause = jobs.preparation_pause.lock().unwrap().take();
        #[cfg(test)]
        let panic_write = jobs.preparation_panic.load(Ordering::Acquire);
        let (process, files, key) = (jobs.process.clone(), jobs.files.clone(), jobs.key.clone());
        let (registered, ready) = std::sync::mpsc::channel();
        let made = NativeJob::spawn("rb-mailbox-source-prepare", move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // The actual handle must be stored before any native resource
                // inspection, frame construction or write can begin.
                ready.recv().map_err(io::Error::other)?;
                #[cfg(test)]
                NativePause::at(&mut pause, true)?;
                files.check()?;
                key.check().map_err(io::Error::other)?;
                data.check_system_files()?;
                let lifetime = process.remaining_lifetime_ms()?;
                let frame = data.frame(lifetime).map_err(io::Error::other)?;
                process.send_preparation(&frame)?;
                #[cfg(test)]
                if panic_write {
                    panic!("controlled source preparation panic after write");
                }
                files.check()?;
                key.check().map_err(io::Error::other)?;
                data.check_system_files()?;
                process.check_started()?;
                #[cfg(test)]
                NativePause::at(&mut pause, false)?;
                Ok::<(), io::Error>(())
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
                        "original source preparation operation panicked",
                    ));
                    let _ = process.stop();
                    std::panic::resume_unwind(payload);
                }
            }
        })
        .map_err(|error| jobs.process.remember(error));
        if let Err(unretained) = jobs.preparation.set(made) {
            // Disconnection releases a never-published native actor before
            // its exclusive Drop joins; no write can escape failed storage.
            drop(registered);
            drop(unretained);
            return Err(jobs
                .process
                .remember(io::Error::other("source preparation job already retained")));
        }
        match jobs
            .preparation
            .get()
            .expect("original preparation handle retained")
        {
            Ok(_) => registered.send(()).map_err(|error| {
                let first = jobs.process.remember(io::Error::other(error));
                let _ = jobs.process.stop();
                first
            }),
            Err(error) => {
                jobs.closing.store(true, Ordering::Release);
                jobs.key.stop();
                let _ = jobs.process.stop();
                Err(error.clone())
            }
        }
    }
}
