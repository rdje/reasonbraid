//! Terminal actual source process. No original Host/slot/native-job backreference.
use super::{MailboxSourceBuilder, MailboxSourceEnvironment};
use crate::node::host_admission::{MailboxSourceCompletedData, MailboxSourceReadyData};
use crate::node::host_admission::{MailboxSourceControl, MailboxSourceEndpoint, MailboxSourceStop};
use crate::node::mailbox::PreparedMailboxHostCredentialStdin;
use std::io;
use std::process::{Child, Command, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(in crate::node) struct MailboxSourceProcess {
    environment: Arc<MailboxSourceEnvironment>,
    endpoint: Arc<MailboxSourceEndpoint>,
    pending_control: Mutex<Option<MailboxSourceControl>>,
    control: OnceLock<Arc<MailboxSourceControl>>,
    stop: MailboxSourceStop,
    attempted: AtomicBool,
    clock_attempted: AtomicBool,
    preparation_attempted: AtomicBool,
    preparation_written: AtomicBool,
    state: Mutex<State>,
    first: Mutex<Option<Arc<io::Error>>>,
    startup: OnceLock<Result<(), Arc<io::Error>>>,
    clock_received: OnceLock<Instant>,
    ready_received: OnceLock<MailboxSourceReadyData>,
    completed_received: OnceLock<MailboxSourceCompletedData>,
    dispatch_written: AtomicBool,
    #[cfg(test)]
    panic_after_publish: AtomicBool,
}
struct State {
    command: Option<Command>,
    child: Option<Child>,
    status: Option<ExitStatus>,
    wait_lost: bool,
}

impl MailboxSourceProcess {
    /// Only the actual fixed opaque builder and original endpoint enter. This
    /// claims physical stdio once; it grants no Node/source/provider permission.
    pub(in crate::node) fn prepare(
        builder: MailboxSourceBuilder,
        endpoint: Arc<MailboxSourceEndpoint>,
    ) -> io::Result<Arc<Self>> {
        builder.check()?;
        let MailboxSourceBuilder {
            environment,
            mut command,
        } = builder;
        endpoint.attach_source_stdio(&mut command, environment.cut)?;
        let mut control = MailboxSourceControl::create()?;
        command.stdin(control.take_stdin()?);
        let stop = control.stop_handle();
        Ok(Arc::new(Self {
            environment,
            endpoint,
            pending_control: Mutex::new(Some(control)),
            control: OnceLock::new(),
            stop,
            attempted: AtomicBool::new(false),
            clock_attempted: AtomicBool::new(false),
            preparation_attempted: AtomicBool::new(false),
            preparation_written: AtomicBool::new(false),
            state: Mutex::new(State {
                command: Some(command),
                child: None,
                status: None,
                wait_lost: false,
            }),
            first: Mutex::new(None),
            startup: OnceLock::new(),
            clock_received: OnceLock::new(),
            ready_received: OnceLock::new(),
            completed_received: OnceLock::new(),
            dispatch_written: AtomicBool::new(false),
            #[cfg(test)]
            panic_after_publish: AtomicBool::new(false),
        }))
    }

    pub(in crate::node) fn remember(&self, error: io::Error) -> Arc<io::Error> {
        self.remember_shared(Arc::new(error))
    }
    pub(in crate::node) fn remember_shared(&self, error: Arc<io::Error>) -> Arc<io::Error> {
        let mut first = self
            .first
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        first.get_or_insert(error).clone()
    }
    pub(in crate::node) fn first_error(&self) -> Option<Arc<io::Error>> {
        self.first
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }
    pub(in crate::node) fn failure_result(&self) -> io::Result<()> {
        match self.first_error() {
            Some(error) => Err(io::Error::new(error.kind(), Retained(error))),
            None => Ok(()),
        }
    }
    pub(in crate::node) fn stop(&self) -> io::Result<()> {
        match self.stop.cancel() {
            Ok(()) => Ok(()),
            Err(error) => {
                let first = self.remember(error);
                Err(io::Error::new(first.kind(), Retained(first)))
            }
        }
    }
    pub(in crate::node) fn finish(&self) -> io::Result<()> {
        let stopped = self.stop();
        let joined = self.wait_child();
        stopped.and(joined)
    }

    fn start(&self, loan: &PreparedMailboxHostCredentialStdin<'_>) -> io::Result<()> {
        if self.stop.is_stopped() {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        self.environment.check()?;
        self.endpoint.check()?;
        loan.check().map_err(io::Error::other)?;
        let mut control = self
            .pending_control
            .lock()
            .map_err(|_| io::Error::other("source control owner poisoned"))?
            .take()
            .ok_or_else(|| io::Error::other("original source control missing"))?;
        {
            let mut state = self
                .state
                .lock()
                .map_err(|_| io::Error::other("source process owner poisoned"))?;
            if self.stop.is_stopped() {
                return Err(io::Error::from(io::ErrorKind::BrokenPipe));
            }
            let State { command, child, .. } = &mut *state;
            // Existing helper retains the actual Child before builder drop.
            super::super::spawn_command(command, child)?;
        }
        let published = loan
            .publish_source_control(
                &mut control,
                self.environment
                    .cut
                    .min(Instant::now() + Duration::from_secs(5)),
            )
            .map_err(io::Error::other);
        // Retain actual control even on failed publication until native cleanup.
        self.control
            .set(Arc::new(control))
            .map_err(|_| io::Error::other("source control already retained"))?;
        published?;
        self.environment.check()?;
        self.endpoint.check()
    }

    /// Call only inside the acquiring native key-loan scope. Actual source wait
    /// precedes return on success or ordinary startup/publication refusal.
    pub(in crate::node) fn run(
        &self,
        loan: &PreparedMailboxHostCredentialStdin<'_>,
    ) -> io::Result<()> {
        if self.attempted.swap(true, Ordering::AcqRel) {
            return Err(io::Error::other("source start already attempted"));
        }
        let startup = match self.start(loan) {
            Ok(()) => Ok(()),
            Err(error) => {
                let first = self.remember(error);
                if let Err(cleanup) = self.stop() {
                    self.remember(cleanup);
                }
                Err(first)
            }
        };
        if self.startup.set(startup).is_err() {
            self.remember(io::Error::other("original source startup already retained"));
            let _ = self.stop();
        }
        #[cfg(test)]
        if self.control_published() && self.panic_after_publish.load(Ordering::Acquire) {
            panic!("controlled source panic after actual publication");
        }
        if let Err(error) = self.wait_child() {
            self.remember(error);
        }
        self.failure_result()
    }

    /// Exact event, once; neither a supplied clock flag nor a renewed deadline.
    pub(in crate::node) fn receive_clock(&self) -> io::Result<()> {
        if self.clock_attempted.swap(true, Ordering::AcqRel) {
            return Err(io::Error::other("source clock already attempted"));
        }
        let control = self
            .control
            .get()
            .ok_or_else(|| io::Error::from(io::ErrorKind::WouldBlock))?;
        let expected = b"RB-MAILBOX-SOURCE-CLOCK-1\n";
        let mut bytes = vec![0; expected.len()];
        control.read_exact_until(
            &mut bytes,
            self.environment
                .cut
                .min(Instant::now() + Duration::from_secs(5)),
        )?;
        if bytes.as_slice() != expected {
            return Err(io::Error::other("original source clock required"));
        }
        self.clock_received
            .set(Instant::now())
            .map_err(|_| io::Error::other("original source clock already retained"))?;
        Ok(())
    }
    pub(in crate::node) fn remaining_lifetime_ms(&self) -> io::Result<u64> {
        if self.clock_received().is_none() {
            return Err(io::Error::from(io::ErrorKind::WouldBlock));
        }
        self.check_started()?;
        let whole = self
            .deadline()
            .saturating_duration_since(Instant::now())
            .as_millis()
            .min(30000);
        if whole == 0 {
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        Ok(whole as u64)
    }
    /// Internal fixed writer only. No public consumer accepts a supplied frame.
    pub(in crate::node) fn send_preparation(&self, frame: &[u8]) -> io::Result<()> {
        if self.preparation_attempted.swap(true, Ordering::AcqRel) {
            return Err(io::Error::other(
                "source preparation write already attempted",
            ));
        }
        self.check_started()?;
        if self.clock_received().is_none()
            || !(5..=crate::HOST_CONTROL_FRAME_BYTES + 4).contains(&frame.len())
            || u32::from_be_bytes(frame[..4].try_into().expect("bounded prefix")) as usize
                != frame.len() - 4
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bounded original preparation required",
            ));
        }
        self.control
            .get()
            .ok_or_else(|| io::Error::from(io::ErrorKind::WouldBlock))?
            .write_all_until(frame, self.environment.cut)?;
        self.check_started()?;
        self.preparation_written.store(true, Ordering::Release);
        Ok(())
    }
    pub(in crate::node) fn preparation_written(&self) -> bool {
        self.preparation_written.load(Ordering::Acquire)
    }
    pub(in crate::node) fn receive_ready(&self, expected: &serde_json::Value) -> io::Result<()> {
        self.check_started()?;
        if !self.preparation_written() || self.clock_received().is_none() {
            return Err(io::Error::from(io::ErrorKind::WouldBlock));
        }
        let ready = self
            .control
            .get()
            .ok_or_else(|| io::Error::from(io::ErrorKind::WouldBlock))?
            .receive_ready(expected, self.deadline())?;
        self.check_started()?;
        self.ready_received
            .set(ready)
            .map_err(|_| io::Error::other("source Ready already retained"))
    }
    pub(in crate::node) fn check_ready(&self, expected: &serde_json::Value) -> io::Result<()> {
        self.check_started()?;
        self.ready_received
            .get()
            .ok_or_else(|| io::Error::from(io::ErrorKind::WouldBlock))?
            .check_call(expected)
    }
    /// Internal current native owner only; derive bytes from this process's
    /// actual retained Ready. No supplied Ready/frame/source/cut is accepted.
    pub(in crate::node) fn send_dispatch(
        &self,
        expected: &serde_json::Value,
        check: impl Fn() -> io::Result<()>,
    ) -> io::Result<()> {
        self.check_ready(expected)?;
        let ready = self.ready_received.get().expect("actual Ready checked");
        self.control
            .get()
            .ok_or_else(|| io::Error::from(io::ErrorKind::WouldBlock))?
            .send_dispatch(ready, self.deadline(), check)?;
        self.check_ready(expected)?;
        self.dispatch_written.store(true, Ordering::Release);
        Ok(())
    }
    pub(in crate::node) fn dispatch_written(&self) -> bool {
        self.dispatch_written.load(Ordering::Acquire)
    }
    /// Terminal reception uses the retained Ready/Dispatch, not continuing
    /// process liveness: the actual source may already have exited normally.
    pub(in crate::node) fn check_completion_call(
        &self,
        expected: &serde_json::Value,
    ) -> io::Result<()> {
        self.failure_result()?;
        match self.startup_outcome() {
            Some(Ok(())) => {}
            Some(Err(error)) => return Err(io::Error::new(error.kind(), Retained(error))),
            None => return Err(io::Error::from(io::ErrorKind::WouldBlock)),
        }
        if self.stop.is_stopped() {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        if !self.dispatch_written() {
            return Err(io::Error::from(io::ErrorKind::WouldBlock));
        }
        self.ready_received
            .get()
            .ok_or_else(|| io::Error::from(io::ErrorKind::WouldBlock))?
            .check_call(expected)?;
        self.environment.check()?;
        self.endpoint.check()
    }
    /// Fixed native reader only; retain physical DATA before its observer can
    /// disappear. This does not establish source0, body agreement or accounting.
    pub(in crate::node) fn receive_completed(
        &self,
        expected: &serde_json::Value,
    ) -> io::Result<()> {
        self.check_completion_call(expected)?;
        let data = self
            .control
            .get()
            .ok_or_else(|| io::Error::from(io::ErrorKind::WouldBlock))?
            .receive_completed(expected, self.deadline())?;
        self.completed_received
            .set(data)
            .map_err(|_| io::Error::other("source completion already retained"))?;
        self.check_completion_call(expected)
    }
    pub(in crate::node) fn completed_data(&self) -> Option<&MailboxSourceCompletedData> {
        self.completed_received.get()
    }
    pub(in crate::node) fn clock_received(&self) -> Option<Instant> {
        self.clock_received.get().copied()
    }
    #[cfg(test)]
    pub(in crate::node) fn control_published(&self) -> bool {
        self.control.get().is_some()
    }
    /// Actual publication outcome, not source clock acceptance or permission.
    pub(in crate::node) fn startup_outcome(&self) -> Option<Result<(), Arc<io::Error>>> {
        self.startup.get().cloned()
    }
    pub(in crate::node) fn deadline(&self) -> Instant {
        self.environment.cut
    }
    pub(in crate::node) fn check_bindings(
        &self,
        environment: &Arc<MailboxSourceEnvironment>,
        endpoint: &Arc<MailboxSourceEndpoint>,
    ) -> io::Result<()> {
        if !Arc::ptr_eq(&self.environment, environment) || !Arc::ptr_eq(&self.endpoint, endpoint) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "original source environment and endpoint required",
            ));
        }
        self.failure_result()?;
        if self.stop.is_stopped() {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        self.environment.check()?;
        self.endpoint.check()
    }
    pub(in crate::node) fn check_started(&self) -> io::Result<()> {
        self.failure_result()?;
        match self.startup_outcome() {
            Some(Ok(())) => {}
            Some(Err(error)) => return Err(io::Error::new(error.kind(), Retained(error))),
            None => return Err(io::Error::from(io::ErrorKind::WouldBlock)),
        }
        if self.stop.is_stopped() || self.joined_status().is_some() {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        self.environment.check()?;
        self.endpoint.check()
    }

    #[cfg(test)]
    pub(in crate::node) fn panic_after_publish_for_control(&self) {
        self.panic_after_publish.store(true, Ordering::Release);
    }
    #[cfg(test)]
    pub(in crate::node) fn poison_stop_for_control(&self) {
        self.stop.poison_writer_for_control();
    }

    fn wait_child(&self) -> io::Result<()> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        wait(&mut state)
    }
    /// Actual consumed status only, observed after the fixed native job joins.
    pub(in crate::node) fn joined_status(&self) -> Option<Option<ExitStatus>> {
        let state = self.state.try_lock().ok()?;
        (!state.wait_lost && state.child.is_none() && state.command.is_none())
            .then_some(state.status)
    }
}

fn wait(state: &mut State) -> io::Result<()> {
    if state.wait_lost {
        return Err(io::Error::other("original source wait ownership lost"));
    }
    if let Some(child) = state.child.as_mut() {
        loop {
            match child.wait() {
                Ok(status) => {
                    state.status = Some(status);
                    state.child = None;
                    break;
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    state.wait_lost = true;
                    return Err(error);
                }
            }
        }
    }
    state.command.take(); // Only confirmed no Child or exact consumed wait.
    Ok(())
}
impl Drop for MailboxSourceProcess {
    fn drop(&mut self) {
        let _ = self.stop.cancel();
        let state = self
            .state
            .get_mut()
            .unwrap_or_else(|poison| poison.into_inner());
        let _ = wait(state);
    }
}
#[derive(Debug)]
struct Retained(Arc<io::Error>);
impl std::fmt::Display for Retained {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for Retained {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.0.as_ref())
    }
}
