//! Original Call retains the fixed native reader; no native owner backreference.
use super::*;
use crate::node::host_admission::{MailboxWorkerTerminalData, MailboxWorkerTerminalRead};

pub(super) struct TerminalSlot {
    native: Job,
    read: Arc<MailboxWorkerTerminalRead>,
}
#[cfg(test)]
pub(super) struct NativePause {
    entered: std::sync::mpsc::SyncSender<()>,
    release: std::sync::mpsc::Receiver<()>,
}
impl TerminalSlot {
    pub(super) fn stop(&self) -> Result<(), Arc<io::Error>> {
        self.read.stop().map_err(|error| self.read.remember(error))
    }
    pub(super) async fn join(&self) -> Result<(), Arc<io::Error>> {
        if let Err(error) = wait(&self.native).await {
            return Err(self
                .read
                .first_error()
                .unwrap_or_else(|| self.read.remember(io::Error::new(error.kind(), error))));
        }
        self.read.first_error().map_or(Ok(()), Err)
    }
    pub(super) fn joined(&self) -> bool {
        super::super::super::super::super::joined(&self.native)
    }
}
impl Drop for TerminalSlot {
    fn drop(&mut self) {
        // Actual shared pipes can stop without the physical Child/wait mutex.
        // NativeJob field Drop consumes its thread before read/input guards.
        let _ = self.read.stop();
    }
}
fn host_failure(slot: &TerminalSlot, error: MailboxHostError) -> MailboxHostError {
    let kind = match &error {
        MailboxHostError::Source(error) => error.kind(),
        MailboxHostError::Expired => io::ErrorKind::TimedOut,
        _ => io::ErrorKind::Other,
    };
    let first = slot.read.remember(io::Error::new(kind, error));
    let _ = slot.read.stop();
    failure(first, None)
}
impl PreparedMailboxHostReceivedCall {
    /// Internal receive stage only. Keep original claim/handle before SQL waits;
    /// no caller source/frame/status/cut/IO callback or outer completion grant.
    pub(in crate::node) async fn receive_worker_terminal(&self) -> Result<(), MailboxHostError> {
        let child = &self.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let slot = {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::WorkerTerminalIncomplete)?;
            open(&child.slot)?;
            if self.slot.terminal.get().is_some() {
                return Err(MailboxHostError::WorkerTerminalClaimed);
            }
            {
                let calls = self
                    .ready
                    .slot
                    .calls
                    .lock()
                    .map_err(|_| MailboxHostError::WorkerTerminalIncomplete)?;
                if !self.slot.received.load(Ordering::Acquire)
                    || !calls
                        .get(self.sequence as usize - 1)
                        .is_some_and(|actual| Arc::ptr_eq(actual, &self.slot))
                {
                    return Err(MailboxHostError::WorkerTerminalIncomplete);
                }
                if self.ready.slot.next_blocks_terminal(calls.len())? {
                    return Err(MailboxHostError::WorkerTerminalClaimed);
                }
            }
            let physical = child
                .launch
                .channel
                .slot
                .channel
                .get()
                .ok_or(MailboxHostError::ChannelIncomplete)?;
            let read = physical
                .prepare_terminal_read()
                .map_err(MailboxHostError::Source)?;
            let slot = Arc::new(TerminalSlot {
                native: OnceLock::new(),
                read,
            });
            self.slot
                .terminal
                .set(slot.clone())
                .map_err(|_| MailboxHostError::WorkerTerminalClaimed)?;
            let call = self
                .data()
                .source_labels()
                .map_err(|error| host_failure(&slot, error))?;
            slot.read
                .check_call(&call, self.monotonic_deadline())
                .map_err(|error| host_failure(&slot, MailboxHostError::Source(error)))?;
            #[cfg(test)]
            let pause = self.slot.terminal_pause.lock().unwrap().take();
            let read = slot.read.clone();
            let physical = physical.clone();
            let (registered, signal) = std::sync::mpsc::channel();
            let made = NativeJob::spawn("rb-mailbox-worker-terminal", move || {
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    signal.recv().map_err(io::Error::other)?;
                    let result = read.run();
                    #[cfg(test)]
                    if let Some(pause) = pause {
                        pause.entered.send(()).map_err(|error| {
                            io::Error::other(format!(
                                "worker terminal after-read witness signal: {error}"
                            ))
                        })?;
                        pause
                            .release
                            .recv_timeout(std::time::Duration::from_secs(5))
                            .map_err(io::Error::other)?;
                    }
                    result?;
                    physical.wait_terminal_child(&read)?;
                    read.failure_result()
                }));
                match outcome {
                    Ok(Ok(())) => read.failure_result(),
                    Ok(Err(error)) => {
                        read.remember(error);
                        let _ = read.stop();
                        read.failure_result()
                    }
                    Err(payload) => {
                        read.remember(io::Error::other("original worker terminal read panicked"));
                        let _ = read.stop();
                        std::panic::resume_unwind(payload);
                    }
                }
            })
            .map_err(|error| slot.read.remember(error));
            if let Err(unretained) = slot.native.set(made) {
                drop(registered);
                drop(unretained);
                return Err(failure(
                    slot.read.remember(io::Error::other(
                        "original worker terminal job already retained",
                    )),
                    None,
                ));
            }
            match slot.native.get().expect("actual terminal job retained") {
                Ok(_) => registered.send(()).map_err(|error| {
                    let first = slot.read.remember(io::Error::other(error));
                    let _ = slot.read.stop();
                    failure(first, None)
                })?,
                Err(error) => {
                    let _ = slot.read.stop();
                    return Err(failure(error.clone(), None));
                }
            }
            slot
        };
        // Read/join is terminal observation, not a new work grant. Recheck
        // current SQL after it finishes so an actual Child wait cannot make a
        // concurrent resource try_lock look like a terminal failure.
        slot.join().await.map_err(|error| failure(error, None))?;
        self.check_local()
            .await
            .map_err(|error| host_failure(&slot, error))?;
        let _startup = startup
            .startup
            .lifecycle
            .preparing()
            .map_err(|error| host_failure(&slot, error))?;
        let _child = child
            .slot
            .gate
            .lock()
            .map_err(|_| host_failure(&slot, MailboxHostError::WorkerTerminalIncomplete))?;
        open(&child.slot).map_err(|error| host_failure(&slot, error))?;
        let call = self
            .data()
            .source_labels()
            .map_err(|error| host_failure(&slot, error))?;
        slot.read
            .check_call(&call, self.monotonic_deadline())
            .map_err(|error| host_failure(&slot, MailboxHostError::Source(error)))?;
        if slot.read.data().is_none() {
            return Err(host_failure(
                &slot,
                MailboxHostError::WorkerTerminalIncomplete,
            ));
        }
        Ok(())
    }
    /// Actual retained DATA only. A copied value cannot recreate its read/job.
    pub(in crate::node) fn worker_terminal_data(&self) -> Option<&MailboxWorkerTerminalData> {
        self.slot.terminal.get()?.read.data()
    }
    pub(in crate::node) fn worker_terminal_failure(&self) -> Option<Arc<io::Error>> {
        self.slot.terminal.get()?.read.first_error()
    }
    pub(in crate::node) fn fail_worker_terminal(&self, error: MailboxHostError) {
        if let Some(slot) = self.slot.terminal.get() {
            let _ = host_failure(slot, error);
        }
    }
    pub(in crate::node) fn check_worker_terminal(
        &self,
    ) -> Result<&MailboxWorkerTerminalData, MailboxHostError> {
        let slot = self
            .slot
            .terminal
            .get()
            .ok_or(MailboxHostError::WorkerTerminalIncomplete)?;
        slot.read
            .failure_result()
            .map_err(MailboxHostError::Source)?;
        if !slot.joined() {
            return Err(MailboxHostError::WorkerTerminalIncomplete);
        }
        self.ready
            .input
            .clock
            .child
            .launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .check_terminal_child(&slot.read)
            .map_err(MailboxHostError::Source)?;
        slot.read
            .check_call(&self.data().source_labels()?, self.monotonic_deadline())
            .map_err(MailboxHostError::Source)?;
        slot.read
            .data()
            .ok_or(MailboxHostError::WorkerTerminalIncomplete)
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn pause_worker_terminal_for_test(
        &self,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        *self.slot.terminal_pause.lock().unwrap() = Some(NativePause { entered, release });
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn worker_terminal_pending_for_test(&self) -> bool {
        self.slot
            .terminal
            .get()
            .is_some_and(|slot| !slot.joined() && slot.read.data().is_some())
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn worker_terminal_child_waited_for_test(&self) -> bool {
        self.ready
            .input
            .clock
            .child
            .launch
            .channel
            .slot
            .channel
            .get()
            .unwrap()
            .terminal_child_joined_for_test()
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn assert_worker_terminal_data_for_test(&self, expected: &str) {
        let data = self
            .worker_terminal_data()
            .expect("actual retained terminal DATA");
        let Some(crate::GuestMailboxAnswer::Answer(body)) = data.answer() else {
            panic!(
                "actual complete answer DATA required; lifecycle={:?}",
                data.lifecycle()
            );
        };
        assert_eq!(body.as_str(), expected);
        let life = data.lifecycle();
        assert_eq!(life.scope_id, self.data().scope_id());
        assert_eq!(life.source_sequence, Some(self.sequence));
        assert_eq!(life.vm_thread, crate::MailboxVmThreadData::Joined);
        assert!(
            life.call_flow_completed
                && life.answer_published
                && !life.failure_observed
                && life.work_stopped
        );
        let capture = life.capture.as_ref().unwrap();
        assert_eq!(capture.child_exit, 0);
        assert_eq!(capture.outcome, crate::MailboxVmOutcomeData::Completed);
        assert!(
            capture.direct_child_reaped
                && capture.group_signals_confirmed
                && capture.output_complete
                && capture.final_cpu_observed
                && capture.input_and_boot_reverified
        );
    }
}
