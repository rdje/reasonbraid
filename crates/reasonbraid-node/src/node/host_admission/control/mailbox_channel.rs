//! Physical creator, fixed child and direct cleanup; original binding is separate.
use std::io;
use std::process::{Child, Command, ExitStatus};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use super::{refused, MailboxWorkerEnvironment};
mod source_endpoint;
mod terminal;
use crate::node::host_admission::data_control::with_cleanup;
use crate::node::host_admission::guest_control::SerialChannels;
use crate::node::mailbox::{MailboxStartupFrames, MailboxWorkerInputs};
pub(in crate::node) use source_endpoint::MailboxSourceEndpoint;
pub(in crate::node) use terminal::MailboxWorkerTerminalRead;

pub(in crate::node) struct MailboxChannel {
    state: Mutex<ChannelState>,
}
struct ChannelState {
    channels: Arc<SerialChannels>,
    command: Option<Command>,
    launch_attempted: bool,
    prepared: bool,
    spawn_attempted: bool,
    child: Option<Child>,
    started: bool,
    status: Option<ExitStatus>,
    wait_lost: bool,
    closed: bool,
    first_error: Option<Arc<io::Error>>,
    cleanup_error: Option<Arc<io::Error>>,
    clock_attempted: bool,
    clock_received: bool,
    input_attempted: bool,
    input_sent: bool,
    ready_attempted: bool,
    ready_payload: Option<Vec<u8>>,
    execution_payload: Option<Vec<u8>>,
    execution_sent: bool,
    call_payloads: Vec<Option<CallPayload>>,
    terminal_attempted: bool,
    terminal: Option<Arc<MailboxWorkerTerminalRead>>,
    terminal_waited: bool,
    // Terminal file/environment guards outlive native stdio/child consumers;
    // they retain no original Host/Startup/slot and create no root cycle.
    inputs: Option<Arc<MailboxWorkerInputs>>,
}
struct CallPayload {
    bytes: Vec<u8>,
    cut: Instant,
    source: Option<Arc<MailboxSourceEndpoint>>,
}
impl ChannelState {
    fn terminal_child_joined(&self) -> bool {
        self.terminal_waited
            && self.child.is_none()
            && self.status.is_some_and(|status| status.success())
            && self
                .terminal
                .as_ref()
                .is_some_and(|read| read.data().is_some() && read.first_error().is_none())
    }
    fn check(&self) -> io::Result<()> {
        if self.closed || self.wait_lost || self.first_error.is_some() {
            return Err(refused("original mailbox channel stopped or failed"));
        }
        if let Some(inputs) = &self.inputs {
            inputs.check()?;
        }
        if self.prepared {
            let owner_missing = if self.started {
                (self.child.is_none() && !self.terminal_child_joined()) || self.command.is_some()
            } else {
                self.command.is_none() || self.child.is_some()
            };
            if self.channels.has_stdin() || owner_missing {
                return Err(refused("original fixed mailbox builder missing"));
            }
            if self.clock_received {
                self.channels.check_published_resources()
            } else {
                self.channels.check_preparation_resources()
            }
        } else {
            self.channels.check_preparation()
        }
    }

    fn retain_error(&mut self, error: io::Error) -> io::Error {
        let kind = error.kind();
        let actual = Arc::new(error);
        if self.first_error.is_none() {
            self.first_error = Some(actual.clone());
        } else if self.cleanup_error.is_none() {
            self.cleanup_error = Some(actual.clone());
        }
        io::Error::new(kind, RetainedError(actual))
    }

    // No deadline, path-based kill, PID/group signal, detached reaper or refund.
    // Original EOF first; keep actual Child/stdio/input guards until wait returns.
    fn stop_and_wait(&mut self) -> io::Result<()> {
        self.closed = true;
        let close_error = self.channels.cancel().err();
        let result = self.wait_child();
        let result = match result {
            Err(primary) => Err(with_cleanup(primary, close_error)),
            Ok(()) => close_error.map_or(Ok(()), Err),
        };
        result.map_err(|error| self.retain_error(error))
    }
    fn wait_child(&mut self) -> io::Result<()> {
        if self.wait_lost {
            return Err(refused("original mailbox child wait ownership lost"));
        }
        if let Some(child) = self.child.as_mut() {
            loop {
                match child.wait() {
                    Ok(status) => {
                        self.status = Some(status);
                        self.child = None;
                        break;
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        self.wait_lost = true;
                        return Err(error);
                    }
                }
            }
        }
        // A failed spawn leaves its actual stdin in this builder. Only
        // confirmed no child or successful direct wait permits its release.
        self.command.take();
        Ok(())
    }
}

#[derive(Debug)]
struct RetainedError(Arc<io::Error>);
impl std::fmt::Display for RetainedError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}
impl std::error::Error for RetainedError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.0.as_ref())
    }
}
impl MailboxChannel {
    // Async current checks must not block behind native spawn or child wait.
    fn current_state(&self) -> io::Result<MutexGuard<'_, ChannelState>> {
        self.state.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => io::Error::new(
                io::ErrorKind::WouldBlock,
                "original mailbox native operation in flight",
            ),
            TryLockError::Poisoned(_) => refused("original mailbox channel lock poisoned"),
        })
    }
    pub(in crate::node) fn create(original_calls: u64, cut: Instant) -> io::Result<Self> {
        remaining(cut)?;
        let channels = SerialChannels::create(Some(original_calls))?;
        channels.check_preparation()?;
        let owner = Self {
            state: Mutex::new(ChannelState {
                channels: Arc::new(channels),
                command: None,
                launch_attempted: false,
                prepared: false,
                spawn_attempted: false,
                child: None,
                started: false,
                status: None,
                wait_lost: false,
                closed: false,
                first_error: None,
                cleanup_error: None,
                clock_attempted: false,
                clock_received: false,
                input_attempted: false,
                input_sent: false,
                ready_attempted: false,
                ready_payload: None,
                execution_payload: None,
                execution_sent: false,
                call_payloads: Vec::new(),
                terminal_attempted: false,
                terminal: None,
                terminal_waited: false,
                inputs: None,
            }),
        };
        owner.check(cut)?;
        Ok(owner)
    }
    pub(in crate::node) fn check(&self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        self.current_state()?.check()?;
        remaining(cut)
    }
    pub(in crate::node) fn capacity(&self) -> io::Result<usize> {
        let state = self.current_state()?;
        state.check()?;
        Ok(state.channels.capacity())
    }
    pub(in crate::node) fn prepare_launch(
        &self,
        environment: &MailboxWorkerEnvironment,
        cut: Instant,
    ) -> io::Result<()> {
        remaining(cut)?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        if std::mem::replace(&mut state.launch_attempted, true) {
            return Err(refused("original mailbox launch builder already claimed"));
        }
        if state
            .inputs
            .as_ref()
            .is_some_and(|inputs| !inputs.matches_launch(environment, cut))
        {
            return Err(refused("original mailbox terminal environment mismatch"));
        }
        state.channels.check_preparation()?;
        state.command = Some(environment.fixed_command(cut)?);
        let stdin = Arc::get_mut(&mut state.channels)
            .ok_or_else(|| refused("original mailbox creator shared before handoff"))?
            .take_stdin()?;
        state
            .command
            .as_mut()
            .expect("fixed builder installed before stdio move")
            .stdin(stdin);
        state.prepared = true;
        state.check()?;
        remaining(cut)
    }
    pub(in crate::node) fn bind_inputs(&self, inputs: MailboxWorkerInputs) -> io::Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        if state.inputs.is_some() || state.launch_attempted {
            return Err(refused("original mailbox terminal inputs already claimed"));
        }
        // Store actual guards before any later fallible inspection or handoff.
        state.inputs = Some(Arc::new(inputs));
        state
            .inputs
            .as_ref()
            .expect("terminal inputs installed")
            .check()
    }
    pub(in crate::node) fn check_launch(&self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        let state = self.current_state()?;
        if !state.prepared {
            return Err(refused("original mailbox launch builder incomplete"));
        }
        state.check()?;
        remaining(cut)
    }
    /// Internal native operation only; the original async factory owns admission
    /// and its blocking job. Spawn is not bootstrap, readiness or paid permission.
    pub(in crate::node) fn start_child(&self, cut: Instant) -> io::Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        if std::mem::replace(&mut state.spawn_attempted, true) {
            return Err(refused("original mailbox child already claimed"));
        }
        let result = (|| {
            remaining(cut)?;
            let inputs = state
                .inputs
                .as_ref()
                .ok_or_else(|| refused("original mailbox terminal inputs missing"))?;
            if !inputs.matches_cut(cut) || !state.prepared {
                return Err(refused("original mailbox fixed preparation/cut required"));
            }
            state.check()?;
            let ChannelState { command, child, .. } = &mut *state;
            super::spawn_command(command, child)?;
            state.started = true;
            state.check()?;
            remaining(cut)
        })();
        result.map_err(|error| state.retain_error(error))
    }
    /// Current original custody: actual Child, or its successful terminal wait
    /// bound to the original read. Neither branch is running-process proof.
    pub(in crate::node) fn check_child(&self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        let state = self.current_state()?;
        if !state.started || (state.child.is_none() && !state.terminal_child_joined()) {
            return Err(refused("original mailbox direct child missing"));
        }
        state.check()?;
        remaining(cut)
    }
    /// Direct EOF/wait cleanup remains valid after work expiry or start failure.
    pub(in crate::node) fn finish_child(&self) -> io::Result<()> {
        self.state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?
            .stop_and_wait()
    }
    /// Only the closed original startup with no registered child job uses this
    /// path. Preserve an earlier builder failure independently of cleanup.
    pub(in crate::node) fn finish_preparation(&self) -> (bool, io::Result<()>) {
        let mut state = match self.state.lock() {
            Ok(state) => state,
            Err(_) => {
                return (
                    false,
                    Err(refused("original mailbox channel lock poisoned")),
                )
            }
        };
        if state.started {
            return (
                false,
                Err(refused("actual mailbox child job required for cleanup")),
            );
        }
        let primary = state.first_error.clone();
        let cleanup = state.stop_and_wait();
        let joined = cleanup.is_ok();
        let result = match primary {
            Some(primary) => Err(with_cleanup(
                io::Error::new(primary.kind(), RetainedError(primary)),
                cleanup.err(),
            )),
            None => cleanup,
        };
        (joined, result)
    }
    /// Actual creator transfer and exact mailbox preface once, before input.
    /// The fixed child captures its origin before emitting this causal preface.
    pub(in crate::node) fn bootstrap_clock(&self, cut: Instant) -> io::Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        if std::mem::replace(&mut state.clock_attempted, true) {
            return Err(refused("original mailbox bootstrap/clock already claimed"));
        }
        let result = (|| {
            remaining(cut)?;
            if !state.started
                || state.child.is_none()
                || !state
                    .inputs
                    .as_ref()
                    .is_some_and(|inputs| inputs.matches_cut(cut))
            {
                return Err(refused("original fixed mailbox child/cut required"));
            }
            state.check()?;
            // Serial publication has a five-second operation bound. Cap this
            // one operation without replacing the retained overall startup cut.
            let io_cut = cut.min(Instant::now() + super::MAX_WAIT);
            Arc::get_mut(&mut state.channels)
                .ok_or_else(|| refused("original mailbox creator shared before publication"))?
                .publish(io_cut)?;
            const CLOCK: &[u8] = b"RB-MAILBOX-CLOCK-1\n";
            let mut received = [0; CLOCK.len()];
            state.channels.read_exact_until(&mut received, io_cut)?;
            if received != CLOCK {
                return Err(refused("exact original mailbox clock preface required"));
            }
            state.clock_received = true;
            state.check()?;
            remaining(cut)
        })();
        result.map_err(|error| state.retain_error(error))
    }
    pub(in crate::node) fn check_clock(&self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        let state = self.current_state()?;
        if !state.clock_received {
            return Err(refused("original mailbox clock not received"));
        }
        state.check()?;
        remaining(cut)
    }
    /// Write only sealed original frames over the same actual published pipes.
    /// The I/O borrow holds no child-state mutex, so original cancellation can
    /// stop the writer while retaining reader/pool resources until actual join.
    pub(in crate::node) fn send_input(
        &self,
        frames: &MailboxStartupFrames,
        cut: Instant,
    ) -> io::Result<()> {
        let channels = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| refused("original mailbox channel lock poisoned"))?;
            if std::mem::replace(&mut state.input_attempted, true) {
                return Err(refused("original mailbox input send already claimed"));
            }
            let checked = (|| {
                remaining(cut)?;
                frames.check(self, cut)?;
                if !state.clock_received {
                    return Err(refused("original mailbox clock required before input"));
                }
                state.check()
            })();
            if let Err(error) = checked {
                return Err(state.retain_error(error));
            }
            state.channels.clone()
        };
        let io_cut = cut.min(Instant::now() + super::MAX_WAIT);
        let result = (|| {
            for frame in frames.frames() {
                channels.write_all_until(frame, io_cut)?;
            }
            remaining(cut)
        })();
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        let result = result.and_then(|()| {
            // Preserve the actual completed write even if a later current check
            // refuses. Neither this flag nor success proves receiver acceptance.
            state.input_sent = true;
            state.check()?;
            remaining(cut)
        });
        result.map_err(|error| state.retain_error(error))
    }
    pub(in crate::node) fn check_input_sent(&self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        let state = self.current_state()?;
        if !state.input_sent {
            return Err(refused("original mailbox full input not sent"));
        }
        state.check()?;
        remaining(cut)
    }
    /// Once read one actual bounded reply from the original published channel.
    /// Keep raw DATA before post-checks; the original async owner parses scope.
    pub(in crate::node) fn receive_ready(&self, cut: Instant) -> io::Result<()> {
        let channels = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| refused("original mailbox channel lock poisoned"))?;
            if std::mem::replace(&mut state.ready_attempted, true) {
                return Err(refused("original mailbox Ready receive already claimed"));
            }
            let checked = (|| {
                remaining(cut)?;
                if !state.input_sent
                    || !state
                        .inputs
                        .as_ref()
                        .is_some_and(|inputs| inputs.matches_cut(cut))
                {
                    return Err(refused("original mailbox input/cut required before Ready"));
                }
                state.check()
            })();
            if let Err(error) = checked {
                return Err(state.retain_error(error));
            }
            state.channels.clone()
        };
        let result = (|| {
            let mut header = [0; 4];
            channels.read_exact_until(&mut header, cut)?;
            let length = u32::from_be_bytes(header) as usize;
            if !(1..=crate::HOST_CONTROL_FRAME_BYTES).contains(&length) {
                return Err(refused("bounded original mailbox Ready payload required"));
            }
            let mut payload = vec![0; length];
            channels.read_exact_until(&mut payload, cut)?;
            Ok(payload)
        })();
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        let result = result.and_then(|payload| {
            state.ready_payload = Some(payload);
            state.check()?;
            remaining(cut)
        });
        result.map_err(|error| state.retain_error(error))
    }
    /// Already received bounded DATA, never a constructor for original custody.
    pub(in crate::node) fn ready_payload(&self) -> io::Result<Vec<u8>> {
        self.current_state()?
            .ready_payload
            .as_ref()
            .cloned()
            .ok_or_else(|| refused("original mailbox Ready payload missing"))
    }
    pub(in crate::node) fn check_ready(&self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        let state = self.current_state()?;
        if state.ready_payload.is_none() {
            return Err(refused("original mailbox Ready not received"));
        }
        state.check()?;
        remaining(cut)
    }
    /// Publish one bounded original execution frame after fresh Node admission.
    /// This private physical operation proves only pipe writes, never acceptance.
    pub(in crate::node) fn send_execution(&self, frame: &[u8], cut: Instant) -> io::Result<()> {
        let channels = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| refused("original mailbox channel lock poisoned"))?;
            if state.execution_payload.is_some() {
                return Err(refused("original mailbox execution already claimed"));
            }
            if !(5..=crate::HOST_CONTROL_FRAME_BYTES + 4).contains(&frame.len())
                || u32::from_be_bytes(frame[..4].try_into().expect("bounded execution prefix"))
                    as usize
                    != frame.len() - 4
            {
                return Err(refused("bounded original execution frame required"));
            }
            state.execution_payload = Some(frame.to_vec()); // Before I/O/current failure.
            let checked = (|| {
                remaining(cut)?;
                if state.ready_payload.is_none()
                    || !state
                        .inputs
                        .as_ref()
                        .is_some_and(|inputs| inputs.matches_cut(cut))
                {
                    return Err(refused("original Ready/cut required before execution"));
                }
                state.check()
            })();
            if let Err(error) = checked {
                return Err(state.retain_error(error));
            }
            state.channels.clone()
        };
        let result = channels.write_all_until(frame, cut.min(Instant::now() + super::MAX_WAIT));
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        let result = result.and_then(|()| {
            state.execution_sent = true;
            state.check()?;
            remaining(cut)
        });
        result.map_err(|error| state.retain_error(error))
    }
    pub(in crate::node) fn check_execution(&self, frame: &[u8], cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        let state = self.current_state()?;
        if !state.execution_sent
            || state.execution_payload.as_deref() != Some(frame)
            || !state
                .inputs
                .as_ref()
                .is_some_and(|inputs| inputs.matches_cut(cut))
        {
            return Err(refused("original execution frame/write/cut required"));
        }
        state.check()?;
        remaining(cut)
    }
    /// Read only the next original serial Call. Raw bounded DATA stays here
    /// before post-checks; decoding and original scope/caps belong to its slot.
    pub(in crate::node) fn receive_call(
        &self,
        sequence: u64,
        cut: Instant,
        lifetime: Duration,
    ) -> io::Result<()> {
        let channels = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| refused("original mailbox channel lock poisoned"))?;
            if state.terminal_attempted
                || sequence != state.call_payloads.len() as u64 + 1
                || sequence > state.channels.capacity() as u64
                || state.call_payloads.last().is_some_and(Option::is_none)
            {
                return Err(refused("next original bounded mailbox Call required"));
            }
            state.call_payloads.push(None); // Once claim before I/O/check failure.
            let checked = (|| {
                remaining(cut)?;
                if state.ready_payload.is_none()
                    || !state
                        .inputs
                        .as_ref()
                        .is_some_and(|inputs| inputs.matches_cut(cut))
                {
                    return Err(refused("original Ready/cut required before mailbox Call"));
                }
                state.check()
            })();
            if let Err(error) = checked {
                return Err(state.retain_error(error));
            }
            state.channels.clone()
        };
        let result = (|| {
            let mut header = [0; 4];
            channels.read_exact_until(&mut header, cut)?;
            // First complete header receipt, before payload/source/SQL waits.
            // The actual held profile supplies the lifetime, never a caller.
            let call_cut = Instant::now()
                .checked_add(lifetime)
                .ok_or_else(|| refused("mailbox Call lifetime overflow"))?
                .min(cut);
            let length = u32::from_be_bytes(header) as usize;
            if !(1..=crate::HOST_CONTROL_FRAME_BYTES).contains(&length) {
                return Err(refused("bounded original mailbox Call payload required"));
            }
            let mut payload = vec![0; length];
            channels.read_exact_until(&mut payload, call_cut)?;
            Ok(CallPayload {
                bytes: payload,
                cut: call_cut,
                source: None,
            })
        })();
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        let result = result.and_then(|payload| {
            // capacity is at most8; the claim above bounds this conversion/index.
            let call_cut = payload.cut;
            state.call_payloads[sequence as usize - 1] = Some(payload);
            state.check()?;
            remaining(call_cut)
        });
        result.map_err(|error| state.retain_error(error))
    }
    pub(in crate::node) fn call_payload(&self, sequence: u64) -> io::Result<Vec<u8>> {
        if !(1..=8).contains(&sequence) {
            return Err(refused("bounded original mailbox Call required"));
        }
        self.current_state()?
            .call_payloads
            .get(sequence as usize - 1)
            .and_then(Option::as_ref)
            .map(|payload| payload.bytes.clone())
            .ok_or_else(|| refused("original mailbox Call payload missing"))
    }
    pub(in crate::node) fn call_deadline(&self, sequence: u64) -> io::Result<Instant> {
        if !(1..=8).contains(&sequence) {
            return Err(refused("bounded original mailbox Call required"));
        }
        self.current_state()?
            .call_payloads
            .get(sequence as usize - 1)
            .and_then(Option::as_ref)
            .map(|payload| payload.cut)
            .ok_or_else(|| refused("original mailbox Call cut missing"))
    }
    pub(in crate::node) fn check_call(&self, sequence: u64, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        if self.call_deadline(sequence)? != cut {
            return Err(refused("original mailbox Call cut changed"));
        }
        self.call_payload(sequence)?;
        self.current_state()?.check()?;
        remaining(cut)
    }
    #[cfg(test)]
    pub(in crate::node) fn call_read_attempted_for_test(&self) -> bool {
        !self.state.lock().unwrap().call_payloads.is_empty()
    }
    #[cfg(test)]
    pub(in crate::node) fn native_exit_code_for_test(&self) -> Option<i32> {
        let state = self.state.lock().unwrap();
        assert!(state.child.is_none() && state.command.is_none() && !state.wait_lost);
        state.status.expect("actual direct wait required").code()
    }
    #[cfg(test)]
    pub(in crate::node) fn inject_bad_clock_for_test(&self) {
        self.state
            .lock()
            .unwrap()
            .channels
            .inject_bad_mailbox_clock_for_test();
    }
    #[cfg(test)]
    pub(in crate::node) fn assert_clock_for_test(&self) {
        let state = self.state.lock().unwrap();
        assert!(state.clock_received);
        state
            .channels
            .assert_control_read_retired_publishers_for_test();
    }
    #[cfg(test)]
    pub(in crate::node) fn has_waited_child_for_test(&self) -> bool {
        let state = self.state.lock().unwrap();
        state.status.is_some() && state.child.is_none()
    }
    #[cfg(test)]
    pub(in crate::node) fn native_child_for_test(&self) -> u32 {
        let mut state = self.state.lock().unwrap();
        let child = state.child.as_mut().unwrap();
        let observed = child.try_wait().unwrap();
        let id = child.id();
        if let Some(status) = observed {
            state.status = Some(status);
            state.child = None;
        }
        assert!(observed.is_none(), "fixed child exited before original EOF");
        assert!(state.command.is_none());
        id
    }
    #[cfg(test)]
    pub(in crate::node) fn assert_native_cleanup_for_test(&self, started: bool) {
        let state = self.state.lock().unwrap();
        assert_eq!(state.started, started);
        assert!(state.child.is_none());
        assert!(state.command.is_none());
        assert!(!state.wait_lost);
        if started {
            assert_eq!(state.status.unwrap().code(), Some(1));
        } else {
            assert!(state.status.is_none());
            assert_eq!(
                state.first_error.as_ref().unwrap().kind(),
                io::ErrorKind::NotFound
            );
        }
    }
    #[cfg(test)]
    pub(in crate::node) fn inject_missing_cwd_for_test(&self, missing: &std::path::Path) {
        assert!(!missing.exists());
        self.state
            .lock()
            .unwrap()
            .command
            .as_mut()
            .unwrap()
            .current_dir(missing);
    }
    #[cfg(test)]
    pub(in crate::node) fn assert_stdin_peer_for_test(&self, held: bool) {
        self.state
            .lock()
            .unwrap()
            .channels
            .assert_stdin_peer_for_test(held);
    }
    #[cfg(test)]
    pub(in crate::node) fn set_inheritable_for_test(&self, inheritable: bool) {
        self.state
            .lock()
            .unwrap()
            .channels
            .set_preparation_inheritable_for_test(inheritable);
    }
    #[cfg(test)]
    pub(in crate::node) fn assert_inputs_for_test(&self, expected: &MailboxWorkerInputs) {
        assert!(self
            .state
            .lock()
            .unwrap()
            .inputs
            .as_ref()
            .unwrap()
            .is_same_inputs(expected));
    }
}
impl Drop for MailboxChannel {
    fn drop(&mut self) {
        // Exclusive cleanup can recover poisoned storage, but never repeats a
        // lost native wait. This Drop creates no durable cleanup/accounting proof.
        let state = self
            .state
            .get_mut()
            .unwrap_or_else(|error| error.into_inner());
        let _ = state.stop_and_wait();
    }
}
fn remaining(cut: Instant) -> io::Result<()> {
    if Instant::now() >= cut {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "original mailbox channel cut expired",
        ));
    }
    Ok(())
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn mailbox_creator_channels_hold_bounded_untouched_original_resources_and_cut() {
        let cut = Instant::now() + Duration::from_secs(5);
        for (calls, expected) in [(1, 1), (8, 8), (u64::MAX, 8)] {
            let channel = MailboxChannel::create(calls, cut).unwrap();
            assert_eq!(channel.capacity().unwrap(), expected);
            let held = channel.state.lock().unwrap();
            assert_eq!(
                channel.check(cut).unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            assert_eq!(
                channel.capacity().unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            assert_eq!(
                channel.check_launch(cut).unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            assert_eq!(
                channel.check_child(cut).unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            drop(held);
            channel.check(cut).unwrap();
            channel.set_inheritable_for_test(true);
            assert!(channel.check(cut).is_err());
            assert!(channel.capacity().is_err());
            channel.set_inheritable_for_test(false);
            channel.check(cut).unwrap();
            assert!(channel.check(Instant::now()).is_err());
        }
        assert!(MailboxChannel::create(0, cut).is_err());
        assert!(MailboxChannel::create(1, Instant::now()).is_err());
    }

    #[test]
    fn fixed_mailbox_builder_retains_original_stdin_after_native_spawn_error_until_cleanup() {
        let cut = Instant::now() + Duration::from_secs(5);
        let environment = MailboxWorkerEnvironment::open(cut).unwrap();
        let channel = MailboxChannel::create(1, cut).unwrap();
        assert!(channel.check_launch(cut).is_err());
        channel.prepare_launch(&environment, cut).unwrap();
        assert!(channel.prepare_launch(&environment, cut).is_err());
        channel.check_launch(cut).unwrap();
        channel.check(cut).unwrap();
        assert_eq!(channel.capacity().unwrap(), 1);
        let mut state = channel.state.lock().unwrap();
        assert!(!state.channels.has_stdin());
        assert!(state.channels.check_preparation().is_err());
        state.channels.assert_stdin_peer_for_test(true);
        // Native ownership control only: inject an impossible cwd into this
        // private builder to exercise actual OS spawn failure, not a Node API.
        let missing = reasonbraid_core::repository_root()
            .unwrap()
            .join(environment.relative())
            .join("missing-spawn-cwd");
        assert!(!missing.exists());
        state.command.as_mut().unwrap().current_dir(missing);
        let mut child = None;
        let result =
            crate::node::host_admission::control::spawn_command(&mut state.command, &mut child);
        if result.is_ok() {
            state.channels.cancel().unwrap();
            child.as_mut().unwrap().wait().unwrap();
            panic!("injected missing cwd unexpectedly started a child");
        }
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(child.is_none());
        assert!(state.command.is_some());
        state.channels.assert_stdin_peer_for_test(true);
        state.command.take(); // Exclusive native control cleanup after failed spawn.
        state.channels.assert_stdin_peer_for_test(false);
        println!("mailbox builder witness: fixed actual builder retains original moved stdin through native missing-cwd spawn failure; no child returned, actual peer stays open until builder cleanup then EOF. Injected native ownership control only, no mailbox startup/Ready/Call or paid permission");
    }
}
